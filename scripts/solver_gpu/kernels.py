"""Resident alternating DCFR for explicit HU river / one-bet turn subtrees.

Every regret, strategy, reach-dependent terminal CFV and backwards propagation
below runs on the device. CPU supplies physical card ranks and final independent
BR validation. This is a separate backend, not an upstream numerical patch.
"""
from .ptx import Program

POINTERS=['w0','w1','p0','p1','r0','r1','s0','s1','c0','c1','v0','v1','rank0','rank1','m0','m1','river','half','bets','br0','br1']
PARAMS=[(x,'u64') for x in POINTERS]+[(x,'f32') for x in ['alpha','beta','gamma','invz','root_half']]+[('mode','u32')]

def compile_kernels(n0,n1,boards,sizes,turn,prefix=False):
    from .prefix import NAMES,compile_prefix
    params=PARAMS+[(x,'u64') for x in NAMES] if prefix else PARAMS
    B,K=boards,sizes;G=B*(2 if turn else 1);L0=G*(K+1)*n0;L1=G*K*2*n1
    def base(name,count):
        p=Program(name,params)
        for name,_ in params:p.param(name)
        return p,p.thread(count)
    def sign(p,a,b):return p.sub(p.select(1.,0.,p.compare('gt',a,b)),p.select(1.,0.,p.compare('lt',a,b)))
    def offset(p,g,a,n,actions):return p.add(p.mul(p.add(p.mul(g,actions),a),n),0)
    def common(p,own,index,other,j,public=None):
        mask=p.load('m'+str(own),index,'u64')
        if public is not None:mask=p.op('or',mask,public)
        return p.compare('ne',p.op('and',mask,p.load('m'+str(other),j,'u64')),0)
    def root0(p,i):
        check=p.mov(0.);call=p.mov(0.)
        def sum_r(r):
            p.accumulate(check,p.load('v0',p.add(p.mul(r,n0),i)))
            p.accumulate(call,p.load('v0',p.add(p.mul(p.add(r,B),n0),i)))
        p.loop(B,sum_r)
        def folds(j):
            nxt=p.label('NEXT');p.branch(nxt,common(p,0,i,1,j))
            reach=p.mul(p.load('w1',j),p.sub(p.mov(1.),p.load('p1',p.add(j,L1+n1))))
            p.accumulate(call,p.mul(p.mul(reach,p.param('root_half')),p.param('invz')));p.mark(nxt)
        p.loop(n1,folds);return [check,call]
    def root1(p,j):
        fold=p.mov(0.);call=p.mov(0.);check=p.mov(0.)
        def sum_r(r):
            p.accumulate(check,p.load('v1',p.add(p.mul(r,n1),j)))
            p.accumulate(call,p.load('v1',p.add(p.mul(p.add(r,B),n1),j)))
        p.loop(B,sum_r)
        def folds(i):
            nxt=p.label('NEXT');p.branch(nxt,common(p,1,j,0,i))
            reach=p.mul(p.load('w0',i),p.load('p0',p.add(i,L0+n0)))
            p.accumulate(fold,p.mul(p.mul(reach,p.mul(p.param('root_half'),-1.)),p.param('invz')));p.mark(nxt)
        p.loop(n0,folds);return [fold,call],check
    def update(p,actor,base_index,n,cfvs,own_reach):
        expected=p.mov(0.)
        for a,c in enumerate(cfvs):p.accumulate(expected,p.mul(p.load('p'+str(actor),p.add(base_index,a*n)),c))
        for a,c in enumerate(cfvs):
            idx=p.add(base_index,a*n);r=p.load('r'+str(actor),idx)
            decay=p.select(p.param('alpha'),p.param('beta'),p.compare('ge',r,0.))
            p.store('r'+str(actor),idx,p.add(p.mul(r,decay),p.sub(c,expected)))
            avg=p.add(p.mul(p.param('gamma'),p.load('s'+str(actor),idx)),p.mul(p.load('p'+str(actor),idx),own_reach))
            p.store('s'+str(actor),idx,avg)

    sources=[]
    for actor,n,L,info_count in [(0,n0,L0,G*n0),(1,n1,L1,G*K*n1)]:
        p,idx=base('policy'+str(actor),info_count+(n if turn else 0))
        root=p.label('ROOT');compute=p.label('COMPUTE')
        start=p.mov(0,'u32');actions=p.mov(0,'u32')
        if turn:p.branch(root,p.compare('ge',idx,info_count))
        if actor==0:p.set(start,p.add(p.mul(p.div(idx,n),n*(K+1)),p.rem(idx,n)));p.set(actions,K+1)
        else:p.set(start,p.add(p.mul(p.div(idx,n),n*2),p.rem(idx,n)));p.set(actions,2)
        p.branch(compute)
        if turn:p.mark(root);p.set(start,p.add(p.sub(idx,info_count),L));p.set(actions,2)
        p.mark(compute);total=p.mov(0.)
        source=p.select(p.param('s'+str(actor)),p.param('r'+str(actor)),p.compare('eq',p.param('mode'),1),kind='u64')
        def load_value(a):
            addr=p.reg('u64');p.emit(f'mul.wide.u32 {addr}, {p.add(start,p.mul(a,n))}, 4;');ptr=p.add(source,addr);v=p.reg('f32');p.emit(f'ld.global.f32 {v}, [{ptr}];');return p.op('max',v,0.)
        p.loop(actions,lambda a:p.accumulate(total,load_value(a)))
        denom=p.reg('f32');p.emit(f'cvt.rn.f32.u32 {denom}, {actions};');uniform=p.div(p.mov(1.),denom)
        def write(a):
            v=load_value(a);prob=p.select(p.div(v,total),uniform,p.compare('gt',total,0.));p.store('p'+str(actor),p.add(start,p.mul(a,n)),prob)
        p.loop(actions,write);sources.append(p.source())

    p,idx=base('values0',G*n0);g=p.div(idx,n0);i=p.rem(idx,n0);r=p.rem(g,B)
    board=p.load('river',r,'u64');own_mask=p.load('m0',i,'u64');dead=p.compare('ne',p.op('and',own_mask,board),0)
    accum=[p.mov(0.) for _ in range(K+1)];half=p.load('half',g);bet=[p.load('bets',p.add(p.mul(g,K),k)) for k in range(K)]
    finish=p.label('FINISH');p.branch(finish,dead)
    rank=p.load('rank0',p.add(p.mul(r,n0),i),'u32')
    def terminal0(j):
        nxt=p.label('NEXT');p.branch(nxt,common(p,0,i,1,j,board))
        q=p.load('w1',j)
        if turn:q=p.mul(q,p.select(p.load('p1',p.add(j,L1+n1)),1.,p.compare('ge',g,B)));q=p.mul(q,1/44)
        q=p.mul(q,p.param('invz'));sgn=sign(p,rank,p.load('rank1',p.add(p.mul(r,n1),j),'u32'))
        p.accumulate(accum[0],p.mul(p.mul(q,sgn),half))
        for k in range(K):
            y=p.load('p1',p.add(p.mul(p.add(p.mul(g,K),k),2*n1),p.add(j,n1)))
            payoff=p.add(p.mul(p.sub(p.mov(1.),y),half),p.mul(p.mul(y,sgn),p.add(half,bet[k])))
            p.accumulate(accum[k+1],p.mul(q,payoff))
        p.mark(nxt)
    p.loop(n1,terminal0);p.mark(finish)
    expected=p.mov(0.);maximum=p.mov(-3.4e38)
    for a,c in enumerate(accum):
        out=p.add(p.mul(p.add(p.mul(g,K+1),a),n0),i);p.store('c0',out,c)
        p.accumulate(expected,p.mul(p.load('p0',out),c));p.set(maximum,p.op('max',maximum,c))
    p.store('v0',idx,p.select(maximum,expected,p.compare('eq',p.param('mode'),1)));sources.append(p.source())

    p,idx=base('update0',G*n0+(n0 if turn else 0));root=p.label('ROOT')
    if turn:p.branch(root,p.compare('ge',idx,G*n0))
    g=p.div(idx,n0);i=p.rem(idx,n0);start=p.add(p.mul(g,(K+1)*n0),i)
    reach=p.mov(1.)
    if turn:p.set(reach,p.select(p.load('p0',p.add(i,L0+n0)),p.load('p0',p.add(i,L0)),p.compare('ge',g,B)))
    cf=[p.load('c0',p.add(start,a*n0)) for a in range(K+1)];update(p,0,start,n0,cf,reach);p.branch('DONE')
    if turn:
        p.mark(root);i=p.sub(idx,G*n0);cf=root0(p,i);start=p.add(i,L0)
        for a,c in enumerate(cf):p.store('c0',p.add(start,a*n0),c)
        update(p,0,start,n0,cf,p.mov(1.))
    sources.append(p.source())

    p,idx=base('values1',G*n1);g=p.div(idx,n1);j=p.rem(idx,n1);r=p.rem(g,B)
    board=p.load('river',r,'u64');own_mask=p.load('m1',j,'u64');dead=p.compare('ne',p.op('and',own_mask,board),0)
    folds=[p.mov(0.) for _ in range(K)];calls=[p.mov(0.) for _ in range(K)];forced=p.mov(0.);half=p.load('half',g);bet=[p.load('bets',p.add(p.mul(g,K),k)) for k in range(K)]
    finish=p.label('FINISH');p.branch(finish,dead);rank=p.load('rank1',p.add(p.mul(r,n1),j),'u32')
    def terminal1(i):
        nxt=p.label('NEXT');p.branch(nxt,common(p,1,j,0,i,board))
        q=p.load('w0',i)
        if turn:q=p.mul(q,p.select(p.load('p0',p.add(i,L0+n0)),p.load('p0',p.add(i,L0)),p.compare('ge',g,B)));q=p.mul(q,1/44)
        q=p.mul(q,p.param('invz'));sgn=sign(p,rank,p.load('rank0',p.add(p.mul(r,n0),i),'u32'))
        x=p.load('p0',p.add(p.mul(g,(K+1)*n0),i));p.accumulate(forced,p.mul(p.mul(p.mul(q,x),sgn),half))
        for k in range(K):
            x=p.load('p0',p.add(p.mul(p.add(p.mul(g,K+1),k+1),n0),i));reach=p.mul(q,x)
            p.accumulate(folds[k],p.mul(reach,p.mul(half,-1.)));p.accumulate(calls[k],p.mul(p.mul(reach,sgn),p.add(half,bet[k])))
        p.mark(nxt)
    p.loop(n0,terminal1);p.mark(finish);current=p.mov(forced);best=p.mov(forced)
    for k in range(K):
        start=p.add(p.mul(p.add(p.mul(g,K),k),2*n1),j);p.store('c1',start,folds[k]);p.store('c1',p.add(start,n1),calls[k])
        p.accumulate(current,p.add(p.mul(p.load('p1',start),folds[k]),p.mul(p.load('p1',p.add(start,n1)),calls[k])));p.accumulate(best,p.op('max',folds[k],calls[k]))
    p.store('v1',idx,p.select(best,current,p.compare('eq',p.param('mode'),1)));sources.append(p.source())

    p,idx=base('update1',G*K*n1+(n1 if turn else 0));root=p.label('ROOT')
    if turn:p.branch(root,p.compare('ge',idx,G*K*n1))
    info=p.div(idx,n1);g=p.div(info,K);j=p.rem(idx,n1);start=p.add(p.mul(info,2*n1),j);cf=[p.load('c1',start),p.load('c1',p.add(start,n1))];reach=p.mov(1.)
    if turn:p.set(reach,p.select(p.load('p1',p.add(j,L1+n1)),1.,p.compare('ge',g,B)))
    update(p,1,start,n1,cf,reach);p.branch('DONE')
    if turn:
        p.mark(root);j=p.sub(idx,G*K*n1);cf,_=root1(p,j);start=p.add(j,L1)
        for a,c in enumerate(cf):p.store('c1',p.add(start,a*n1),c)
        update(p,1,start,n1,cf,p.mov(1.))
    sources.append(p.source())

    for actor,n in [(0,n0),(1,n1)]:
        p,i=base('best'+str(actor),n)
        if turn:
            if actor==0:cf=root0(p,i);v=p.op('max',*cf)
            else:cf,check=root1(p,i);v=p.add(check,p.op('max',*cf))
        else:v=p.load('v'+str(actor),i)
        p.store('br'+str(actor),i,p.mul(v,p.load('w'+str(actor),i)));sources.append(p.source())
    if turn:
        p,i=base('root_current',max(n0,n1));second=p.label('SECOND')
        p.branch(second,p.compare('ge',i,n0));cf=root0(p,i)
        for a,c in enumerate(cf):p.store('c0',p.add(i,L0+a*n0),c)
        p.mark(second);p.branch('DONE',p.compare('ge',i,n1));cf,_=root1(p,i)
        for a,c in enumerate(cf):p.store('c1',p.add(i,L1+a*n1),c)
        sources.append(p.source())
    if prefix:
        sources=[s.replace('.entry values0(','.entry values0_dense(').replace('.entry values1(','.entry values1_dense(') for s in sources]
        sources.append(compile_prefix(n0,n1,B,K,turn,params))
    return '.version 6.0\n.target sm_52\n.address_size 64\n'+ '\n'.join(sources)
