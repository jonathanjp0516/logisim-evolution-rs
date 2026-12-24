from gen import *
import tempfile
TMP=os.path.join(tempfile.mkdtemp(),'sub.circ')
class B:
    def __init__(s): s.b=''; s.x=0; s.y=0
    def place(s): 
        x,y=1000+s.x*400,1000+s.y*400; s.x+=1
        if s.x==40: s.x=0; s.y+=1
        return x,y
    def tun(s,x,y,n,w): s.b+=comp('Wiring','Tunnel',x,y,{'label':n,'width':w})
    def add(s,lib,name,attrs,offs):
        """offs: [(dx,dy,net,width)]"""
        x,y=s.place(); s.b+=comp(lib,name,x,y,attrs)
        for dx,dy,n,w0 in offs:
            if n: s.tun(x+dx,y+dy,n,w0)
    def pin(s,n,w0,out,label=None): s.add('Wiring','Pin',{'type':'output' if out else 'input','width':w0,'label':label or n,'facing':'west' if out else 'east'},[(0,0,n,w0)])
    def g(s,name,ins,out,w0=1): s.add('Gates',name,{'size':'30','width':w0,'inputs':len(ins)},[(0,0,out,w0)]+[(-(30+(10 if name in('NAND Gate','NOR Gate','XOR Gate') else 0)),(-10 if i==0 else 10) if len(ins)==2 else -10+10*i,n,w0) for i,n in enumerate(ins)])
    def split(s,bus,bits):
        x,y=s.place(); w0=len(bits); s.y+=0
        s.b+=comp('Wiring','Splitter',x,y,{'incoming':w0,'fanout':w0,'appear':'left'}); s.tun(x,y,bus,w0)
        for i,n in enumerate(bits): s.tun(x+20,y-10-10*(w0-1)+10*i,n,1)
    def halt(s,bits,mx):
        s.add('Wiring','Clock',{},[(0,0,'clk',1)])
        s.add('Memory','Counter',{'width':bits,'max':hex(mx),'appearance':'classic'},[(-20,20,'clk',1),(0,10,'hlt',1),(0,0,'cycle',bits)])
        s.pin('hlt',1,True,'halt')
def fulladder():
    s=B(); [s.pin(n,1,False) for n in 'abc']; s.g('XOR Gate',['a','b'],'t'); s.g('XOR Gate',['t','c'],'s'); s.g('AND Gate',['a','b'],'u'); s.g('AND Gate',['t','c'],'v'); s.g('OR Gate',['u','v'],'d'); s.pin('s',1,True); s.pin('d',1,True); return ('fa',{'appearance':'classic'},s.b)
def use(s,c,nets,ports_):
    s.add(None,c,{},[(x,y,n,w0) for (x,y,_,w0),n in zip(ports_,nets)])
def subports(name,circs):
    open(TMP,'w').write(project([('main',{},comp(None,name,1000,1000,{}))]+circs)); p=ports(TMP)['main'][(name,1000,1000)]
    return [(x-1000,y-1000,d,w0) for x,y,d,w0 in p]
fa=fulladder(); fp=subports('fa',[fa]); 
def FA(s,a,b,c,su,d):
    i=[p for p in fp if p[2]=='i']; o=[p for p in fp if p[2]=='o']; i.sort(key=lambda p:p[1]); o.sort(key=lambda p:p[1])
    s.add(None,'fa',{},[(x,y,n,1) for (x,y,_,_),n in zip(i,[a,b,c])]+[(x,y,n,1) for (x,y,_,_),n in zip(o,[su,d])])
# 1. gate-level accumulators
def acc(units,W,ticks):
    s=B(); s.halt(24,ticks)
    for u in range(units):
        k='u%d_'%u; s.add('Memory','Random',{'width':W,'seed':u+1,'appearance':'classic'},[(40,20,k+'r',W),(10,40,'clk',1)]); s.split(k+'r',[k+'r%d'%i for i in range(W)])
        s.add('Wiring','Ground',{},[(0,0,k+'c0',1)])
        for i in range(W):
            FA(s,k+'q%d'%i,k+'r%d'%i,k+'c%d'%i,k+'s%d'%i,k+'c%d'%(i+1))
            s.add('Memory','D Flip-Flop',{'appearance':'classic'},[(-40,20,k+'s%d'%i,1),(-40,0,'clk',1),(0,0,k+'q%d'%i,1)])
        s.split(k+'q',[k+'q%d'%i for i in range(W)]); s.pin(k+'q',W,True)
    return project([('main',{},s.b),fa])
# 2. component-level processor: pc -> rom -> regs/alu/ram
def cpu(ticks,n=1):
    s=B(); s.halt(24,ticks); r=random.Random(7)
    for u in range(n):
        k='p%d_'%u; W=32
        s.add('Memory','Counter',{'width':8,'max':'0xff','appearance':'classic'},[(0,0,k+'pc',8),(-20,20,'clk',1)])
        s.add('Memory','ROM',{'addrWidth':8,'dataWidth':16,'appearance':'classic','contents':'addr/data: 8 16\n'+' '.join('%x'%r.getrandbits(16) for _ in range(256))+'\n'},[(0,10,k+'pc',8),(240,60,k+'ir',16)])
        x,y=s.place(); f={'incoming':16,'fanout':5,'appear':'left'}
        for i in range(16): f['bit%d'%i]=0 if i<2 else 1 if i<4 else 2 if i<6 else 3 if i<9 else 4
        s.b+=comp('Wiring','Splitter',x,y,f); s.tun(x,y,k+'ir',16)
        for i,(q_,w0) in enumerate([('rd',2),('ra',2),('rb',2),('op',3),('im',7)]): s.tun(x+20,y-50+10*i,k+q_,w0)
        s.add('Plexers','Decoder',{'select':2,'enable':'false','selloc':'bl'},[(20,-40+10*i,k+'we%d'%i,1) for i in range(4)]+[(0,0,k+'rd',2)])
        for i in range(4): s.add('Memory','Register',{'width':W,'appearance':'classic'},[(0,0,k+'r%d'%i,W),(-30,0,k+'wb',W),(-20,20,'clk',1),(-30,10,k+'we%d'%i,1)])
        for a in 'ab': s.add('Plexers','Multiplexer',{'select':2,'width':W,'enable':'false'},[(-40,-20+10*i,k+'r%d'%i,W) for i in range(4)]+[(-20,20,k+'r'+a,2),(0,0,k+a,W)])
        s.add('Wiring','Bit Extender',{'in_width':7,'out_width':W,'type':'sign'},[(0,0,k+'imm',W),(-40,0,k+'im',7)])
        s.add('Arithmetic','Adder',{'width':W},[(-40,-10,k+'a',W),(-40,10,k+'b',W),(0,0,k+'o0',W)])
        s.add('Arithmetic','Subtractor',{'width':W},[(-40,-10,k+'a',W),(-40,10,k+'b',W),(0,0,k+'o1',W)])
        for i,gname in enumerate(['AND Gate','OR Gate','XOR Gate']): s.g(gname,[k+'a',k+'b'],k+'o%d'%(i+2),W)
        s.add('Arithmetic','Adder',{'width':W},[(-40,-10,k+'a',W),(-40,10,k+'imm',W),(0,0,k+'o5',W)])
        s.add('Wiring','Bit Extender',{'in_width':W,'out_width':8,'type':'zero'},[(0,0,k+'ad',8),(-40,0,k+'o5',W)])
        s.add('Wiring','Bit Extender',{'in_width':3,'out_width':1,'type':'zero'},[(0,0,k+'st',1),(-40,0,k+'op',3)])
        s.add('Memory','RAM',{'addrWidth':8,'dataWidth':W,'appearance':'classic','asyncread':'true'},[(0,10,k+'ad',8),(0,50,k+'st',1),(0,70,'clk',1),(0,90,k+'b',W),(240,90,k+'o6',W)])
        s.add('Arithmetic','Shifter',{'width':W,'shift':'ll'},[(-40,-10,k+'a',W),(-40,10,k+'sh',5),(0,0,k+'o7',W)])
        s.add('Wiring','Bit Extender',{'in_width':7,'out_width':5,'type':'zero'},[(0,0,k+'sh',5),(-40,0,k+'im',7)])
        s.add('Plexers','Multiplexer',{'select':3,'width':W,'enable':'false'},[(-40,-40+10*i,k+'o%d'%i,W) for i in range(8)]+[(-20,40,k+'op',3),(0,0,k+'wb',W)])
        s.pin(k+'wb',W,True)
    return project([('main',{},s.b)])
# 3. truth table of an array multiplier
def mul(N):
    s=B(); s.pin('A',N,False); s.pin('B',N,False); s.split('A',['a%d'%i for i in range(N)]); s.split('B',['b%d'%i for i in range(N)])
    s.add('Wiring','Ground',{},[(0,0,'z',1)])
    for i in range(N):
        for j in range(N): s.g('AND Gate',['a%d'%j,'b%d'%i],'p%d_%d'%(i,j))
    row=['p0_%d'%j for j in range(N)]+['z']; out=[row[0]]
    for i in range(1,N):
        c='z'; new=[]
        for j in range(N): FA(s,row[j+1],'p%d_%d'%(i,j),c,'s%d_%d'%(i,j),'k%d_%d'%(i,j)); new.append('s%d_%d'%(i,j)); c='k%d_%d'%(i,j)
        row=new+[c]; out.append(row[0])
    s.split('P',out+row[1:]); s.pin('P',2*N,True); return project([('main',{},s.b),fa])
if __name__=='__main__':
    for n,t in dict(acc=acc(8,32,3000),cpu=cpu(600000),cpu16=cpu(25000,16),mul6=mul(6),mul7=mul(7)).items(): open('%s/%s.circ'%(sys.argv[1],n),'w').write(t)
