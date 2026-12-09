"""Tiny typed PTX emitter; no CUDA toolkit/compiler installation is required."""
import struct

class R:
    def __init__(self,kind,name):self.kind=kind;self.name=name
    def __str__(self):return self.name

def immediate(value,kind):
    if isinstance(value,R):return str(value)
    if kind=='f32':return '0f'+struct.pack('>f',float(value)).hex()
    return str(value)

class Program:
    def __init__(self,name,params):
        self.name=name;self.params=params;self.count={'u32':0,'u64':0,'f32':0,'pred':0};self.lines=[];self.labels=0;self.loaded={}
    def reg(self,kind):
        self.count[kind]+=1;return R(kind,{'u32':'%r','u64':'%rd','f32':'%f','pred':'%p'}[kind]+str(self.count[kind]))
    def emit(self,line):self.lines.append(line)
    def label(self,prefix='L'):
        self.labels+=1;return prefix+str(self.labels)
    def mark(self,label):self.emit(label+':')
    def branch(self,label,pred=None,neg=False):self.emit((('@'+('!' if neg else '')+str(pred)+' ') if pred else '')+'bra '+label+';')
    def param(self,name):
        if name not in self.loaded:
            kind=dict(self.params)[name];r=self.reg(kind);self.emit(f'ld.param.{kind} {r}, [{name}];');self.loaded[name]=r
        return self.loaded[name]
    def mov(self,value,kind='f32'):
        r=self.reg(kind);self.emit(f'mov.{kind} {r}, {immediate(value,kind)};');return r
    def set(self,r,value):self.emit(f'mov.{r.kind} {r}, {immediate(value,r.kind)};')
    def op(self,op,a,b,kind=None):
        kind=kind or (a.kind if isinstance(a,R) else b.kind);r=self.reg(kind)
        suffix='lo.u32' if op=='mul' and kind=='u32' else 'rn.f32' if op=='div' and kind=='f32' else 'b64' if op in ['and','or'] and kind=='u64' else kind
        self.emit(f'{op}.{suffix} {r}, {immediate(a,kind)}, {immediate(b,kind)};');return r
    def add(self,a,b):return self.op('add',a,b)
    def sub(self,a,b):return self.op('sub',a,b)
    def mul(self,a,b):return self.op('mul',a,b)
    def div(self,a,b):return self.op('div',a,b)
    def rem(self,a,b):return self.op('rem',a,b)
    def compare(self,op,a,b,kind=None):
        kind=kind or a.kind;r=self.reg('pred');self.emit(f'setp.{op}.{kind} {r}, {immediate(a,kind)}, {immediate(b,kind)};');return r
    def select(self,yes,no,pred,kind='f32'):
        r=self.reg(kind);self.emit(f'selp.{kind} {r}, {immediate(yes,kind)}, {immediate(no,kind)}, {pred};');return r
    def pointer(self,name,index,kind='f32'):
        wide=self.reg('u64');self.emit(f'mul.wide.u32 {wide}, {immediate(index,"u32")}, {8 if kind=="u64" else 4};');return self.add(self.param(name),wide)
    def load(self,name,index,kind='f32'):
        ptr=self.pointer(name,index,kind);r=self.reg(kind);self.emit(f'ld.global.{kind} {r}, [{ptr}];');return r
    def store(self,name,index,value,kind='f32'):
        ptr=self.pointer(name,index,kind);self.emit(f'st.global.{kind} [{ptr}], {immediate(value,kind)};')
    def increment(self,r,value):self.emit(f'add.{r.kind} {r}, {r}, {immediate(value,r.kind)};')
    def accumulate(self,r,value):self.increment(r,value)
    def thread(self,count):
        block=self.reg('u32');size=self.reg('u32');thread=self.reg('u32')
        self.emit(f'mov.u32 {block}, %ctaid.x;');self.emit(f'mov.u32 {size}, %ntid.x;');self.emit(f'mov.u32 {thread}, %tid.x;')
        idx=self.add(self.mul(block,size),thread);self.branch('DONE',self.compare('ge',idx,count));return idx
    def loop(self,count,body):
        i=self.mov(0,'u32');head=self.label('LOOP');end=self.label('ENDLOOP');self.branch(end,self.compare('eq',count,0,'u32'));self.mark(head);body(i);self.increment(i,1);self.branch(head,self.compare('lt',i,count));self.mark(end)
    def source(self):
        registers='\n'.join(f'.reg .{("b32" if kind=="u32" else "b64" if kind=="u64" else kind)} {prefix}<{self.count[kind]+1}>;' for kind,prefix in [('u32','%r'),('u64','%rd'),('f32','%f'),('pred','%p')] if self.count[kind])
        params=',\n'.join(f'.param .{kind} {name}' for name,kind in self.params)
        return f'.visible .entry {self.name}({params}) {{\n{registers}\n'+ '\n'.join(self.lines)+'\nDONE: ret;\n}\n'
