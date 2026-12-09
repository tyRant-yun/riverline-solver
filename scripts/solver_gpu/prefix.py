"""Sorted-rank/card prefix terminals: O(range) sparse card-list work, no N².

Each card occurs in at most51 physical combos. Prefix sums use compact per-card
rank-sorted lists, not a dense52 x N table. Same-hand inclusion/exclusion and
strict/lower rank boundaries retain ties and blockers exactly.
"""
import numpy as np
from .ptx import Program

NAMES=[f'{name}{p}' for p in [0,1] for name in ['seq_start','seq_len','seq_idx','prefix_start','prefix','bounds','cards','same']]

def prepare(plan):
    B,K,G=plan['B'],plan['K'],plan['G'];out={};masks=plan['masks'];ranks=plan['ranks']
    for actor in [0,1]:
        n=len(masks[actor]);starts=np.zeros((B,53),np.uint32);lengths=np.zeros((B,53),np.uint32);indices=[];sequences=[]
        for r in range(B):
            valid=np.flatnonzero((masks[actor]&plan['river_masks'][r])==0);order=valid[np.argsort(ranks[actor][r,valid],kind='stable')]
            seq=[]
            for card in range(53):
                ids=order if card==52 else order[(masks[actor][order]&(np.uint64(1)<<np.uint64(card)))!=0]
                starts[r,card]=len(indices);lengths[r,card]=len(ids);indices.extend(map(int,ids));seq.append(ids)
            sequences.append(seq)
        offsets=np.zeros((G,K+1,53),np.uint32);size=0
        for g in range(G):
            for c in range(K+1):
                for card in range(53):offsets[g,c,card]=size;size+=int(lengths[g%B,card])+1
        out.update({f'seq_start{actor}':starts,f'seq_len{actor}':lengths,f'seq_idx{actor}':np.array(indices,np.uint32),f'prefix_start{actor}':offsets,f'prefix{actor}':np.zeros(size,np.float32)})
        own=1-actor;cards=np.array([[i for i in range(52) if int(m)&(1<<i)] for m in masks[own]],np.uint32);bounds=np.zeros((B,len(cards),6),np.uint32)
        lookup={int(m):i for i,m in enumerate(masks[actor])};same=np.array([lookup.get(int(m),n) for m in masks[own]],np.uint32)
        for r in range(B):
            own_ranks=ranks[own][r];all_ranks=ranks[actor][r,sequences[r][52]]
            bounds[r,:,0]=np.searchsorted(all_ranks,own_ranks,'left');bounds[r,:,1]=np.searchsorted(all_ranks,own_ranks,'right')
            for slot in range(2):
                for card in np.unique(cards[:,slot]):
                    selected=np.flatnonzero(cards[:,slot]==card);values=ranks[actor][r,sequences[r][int(card)]]
                    bounds[r,selected,2+slot*2]=np.searchsorted(values,own_ranks[selected],'left');bounds[r,selected,3+slot*2]=np.searchsorted(values,own_ranks[selected],'right')
        out.update({f'cards{own}':cards,f'bounds{own}':bounds,f'same{own}':same})
    return out

def compile_prefix(n0,n1,B,K,turn,params):
    G=B*(2 if turn else 1);L0=G*(K+1)*n0;L1=G*K*2*n1;sources=[]
    def base(name,count):
        p=Program(name,params)
        for name,_ in params:p.param(name)
        return p,p.thread(count)
    def reach(p,owner,g,ch,index):
        q=p.load('w'+str(owner),index)
        if turn:
            root=p.load('p1',p.add(index,L1+n1)) if owner==1 else p.select(p.load('p0',p.add(index,L0+n0)),p.load('p0',p.add(index,L0)),p.compare('ge',g,B))
            if owner==1:root=p.select(root,1.,p.compare('ge',g,B))
            q=p.mul(q,root);q=p.mul(q,1/44)
        q=p.mul(q,p.param('invz'))
        if owner==0:q=p.mul(q,p.load('p0',p.add(p.mul(p.add(p.mul(g,K+1),ch),n0),index)))
        else:
            no_policy=p.label('BASECHANNEL');p.branch(no_policy,p.compare('eq',ch,0,'u32'))
            probability=p.load('p1',p.add(p.mul(p.add(p.mul(g,K),p.sub(ch,p.mov(1,'u32'))),2*n1),p.add(index,n1)))
            p.set(q,p.mul(q,probability));p.mark(no_policy)
        return q
    for owner in [0,1]:
        p,idx=base('build_prefix'+str(owner),G*(K+1)*53);card=p.rem(idx,53);info=p.div(idx,53);ch=p.rem(info,K+1);g=p.div(info,K+1);r=p.rem(g,B);seq=p.add(p.mul(r,53),card)
        start=p.load('seq_start'+str(owner),seq,'u32');length=p.load('seq_len'+str(owner),seq,'u32');dst=p.load('prefix_start'+str(owner),idx,'u32');total=p.mov(0.);p.store('prefix'+str(owner),dst,0.)
        def scan(i):
            hand=p.load('seq_idx'+str(owner),p.add(start,i),'u32');p.accumulate(total,reach(p,owner,g,ch,hand));p.store('prefix'+str(owner),p.add(dst,p.add(i,1)),total)
        p.loop(length,scan);sources.append(p.source())
    def evaluate(p,owner,g,ch,i):
        own=1-owner;n=n0 if own==0 else n1;nopp=n1 if owner==1 else n0;r=p.rem(g,B);group=p.mul(p.add(p.mul(g,K+1),ch),53)
        prefix=[];boundsbase=p.mul(p.add(p.mul(r,n),i),6)
        for pos,card in enumerate([p.mov(52,'u32'),p.load('cards'+str(own),p.mul(i,2),'u32'),p.load('cards'+str(own),p.add(p.mul(i,2),1),'u32')]):
            start=p.load('prefix_start'+str(owner),p.add(group,card),'u32');length=p.load('seq_len'+str(owner),p.add(p.mul(r,53),card),'u32')
            total=p.load('prefix'+str(owner),p.add(start,length));lo=p.load('bounds'+str(own),p.add(boundsbase,pos*2),'u32');hi=p.load('bounds'+str(own),p.add(boundsbase,pos*2+1),'u32')
            signed=p.sub(p.add(p.load('prefix'+str(owner),p.add(start,lo)),p.load('prefix'+str(owner),p.add(start,hi))),total);prefix.append((total,signed))
        compatible=p.sub(p.sub(prefix[0][0],prefix[1][0]),prefix[2][0]);signed=p.sub(p.sub(prefix[0][1],prefix[1][1]),prefix[2][1])
        same=p.load('same'+str(own),i,'u32');end=p.label('NOSAME');p.branch(end,p.compare('eq',same,nopp));p.set(compatible,p.add(compatible,reach(p,owner,g,ch,same)));p.mark(end)
        return compatible,signed
    p,idx=base('values0',G*n0);g=p.div(idx,n0);i=p.rem(idx,n0);r=p.rem(g,B);dead=p.compare('ne',p.op('and',p.load('m0',i,'u64'),p.load('river',r,'u64')),0)
    end=p.label('DEAD');half=p.load('half',g);values=[p.mov(0.) for _ in range(K+1)];p.branch(end,dead)
    comp,sgn=evaluate(p,1,g,p.mov(0,'u32'),i);p.set(values[0],p.mul(sgn,half))
    for k in range(K):
        callcomp,callsgn=evaluate(p,1,g,p.mov(k+1,'u32'),i);bet=p.load('bets',p.add(p.mul(g,K),k));p.set(values[k+1],p.add(p.mul(p.sub(comp,callcomp),half),p.mul(callsgn,p.add(half,bet))))
    p.mark(end);expected=p.mov(0.);best=p.mov(-3.4e38)
    for a,v in enumerate(values):
        dst=p.add(p.mul(p.add(p.mul(g,K+1),a),n0),i);p.store('c0',dst,v);p.accumulate(expected,p.mul(p.load('p0',dst),v));p.set(best,p.op('max',best,v))
    p.store('v0',idx,p.select(best,expected,p.compare('eq',p.param('mode'),1)));sources.append(p.source())
    p,idx=base('values1',G*n1);g=p.div(idx,n1);j=p.rem(idx,n1);r=p.rem(g,B);dead=p.compare('ne',p.op('and',p.load('m1',j,'u64'),p.load('river',r,'u64')),0)
    end=p.label('DEAD');half=p.load('half',g);folds=[p.mov(0.) for _ in range(K)];calls=[p.mov(0.) for _ in range(K)];forced=p.mov(0.);p.branch(end,dead)
    _,sgn=evaluate(p,0,g,p.mov(0,'u32'),j);p.set(forced,p.mul(sgn,half))
    for k in range(K):
        comp,sgn=evaluate(p,0,g,p.mov(k+1,'u32'),j);bet=p.load('bets',p.add(p.mul(g,K),k));p.set(folds[k],p.mul(p.mul(comp,half),-1.));p.set(calls[k],p.mul(sgn,p.add(half,bet)))
    p.mark(end);current=p.mov(forced);best=p.mov(forced)
    for k in range(K):
        dst=p.add(p.mul(p.add(p.mul(g,K),k),2*n1),j);p.store('c1',dst,folds[k]);p.store('c1',p.add(dst,n1),calls[k]);p.accumulate(current,p.add(p.mul(p.load('p1',dst),folds[k]),p.mul(p.load('p1',p.add(dst,n1)),calls[k])));p.accumulate(best,p.op('max',folds[k],calls[k]))
    p.store('v1',idx,p.select(best,current,p.compare('eq',p.param('mode'),1)));sources.append(p.source())
    return '\n'.join(sources)
