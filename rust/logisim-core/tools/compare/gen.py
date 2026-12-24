"""Random .circ generator: comps are far apart; every port gets a labelled tunnel."""
import random, subprocess, sys, os
LIBS={'Wiring':0,'Gates':1,'Plexers':2,'Arithmetic':3,'Memory':4,'I/O':5,'Base':6,'TTL':7}
F=['east','west','north','south']
R=random
def w(r,hi=64): return str(r.choice([1,2,3,4,5,7,8,8,12,16,31,32,33,63,64] if hi==64 else list(range(1,hi+1))))
def app(r): return r.choice(['classic','logisim_evolution','evolution'])
def b(r): return r.choice(['true','false'])
def gate(r,name,W):
    n=r.choice([2,2,3,4,5,6,7,8,9]) if r.random()<.95 else r.randint(10,64)
    a={'facing':r.choice(F),'width':W,'size':r.choice(['30','50','70']),'inputs':str(n)}
    if r.random()<.25: a['out']=r.choice(['0Z','Z1'])
    if name in('XOR Gate','XNOR Gate') and r.random()<.5: a['xor']='odd'
    for i in range(n):
        if r.random()<.15: a['negate%d'%i]='true'
    return a
def plex(r,W=None,smax=3):
    a={'facing':r.choice(F),'select':str(r.randint(1,smax)),'selloc':r.choice(['tr','bl']),'disabled':r.choice(['0','Z'])}
    if r.random()<.7: a['enable']=b(r)
    if W: a['width']=W
    return a
def split(r,W=None):
    inc=int(W or w(r)); fan=r.randint(1,min(inc+1,8))
    a={'facing':r.choice(F),'incoming':str(inc),'fanout':str(fan),'spacing':str(r.choice([1,1,1,2,3]))}
    if r.random()<.8: a['appear']=r.choice(['left','right','center','legacy'])
    if r.random()<.6:
        for i in range(inc):
            if r.random()<.7: a['bit%d'%i]=r.choice(['none']+[str(k) for k in range(fan)]*2)
    return a
def ram(r):
    a={'addrWidth':str(r.randint(2,5)),'dataWidth':w(r),'appearance':app(r),'databus':r.choice(['bidir','bibus','bibusControlled'])}
    a['trigger']=r.choice(['rising','falling','high','low'])
    a['enables']=r.choice(['line','byte'])
    a['line']=r.choice(['single','dual','quad','octo'])
    a['byteenables']=r.choice(['byteEnables','NobyteEnables'])
    a['asyncread']=b(r); a['readbehav']=r.choice(['raw','war']); a['clearpin']=b(r); a['misaligned']=b(r)
    return a
def rom(r):
    ad=r.randint(2,5); d=int(w(r))
    words=' '.join('%x'%r.getrandbits(d) if r.random()<.8 else '%d*%x'%(r.randint(1,4),r.getrandbits(d)) for _ in range(r.randint(0,2**ad)))
    return {'addrWidth':str(ad),'dataWidth':str(d),'appearance':app(r),'line':r.choice(['single','dual','quad','octo']),
            'misaligned':b(r),'contents':'addr/data: %d %d\n%s\n'%(ad,d,words)}
SPEC={
 **{g:('Gates',(lambda g:lambda r,W:gate(r,g,W))(g)) for g in ['AND Gate','OR Gate','NAND Gate','NOR Gate','XOR Gate','XNOR Gate','Odd Parity','Even Parity']},
 'NOT Gate':('Gates',lambda r,W:{'facing':r.choice(F),'width':W,'size':r.choice(['20','30']),'out':r.choice(['01','01','0Z','Z1'])}),
 'Buffer':('Gates',lambda r,W:{'facing':r.choice(F),'width':W,'out':r.choice(['01','01','0Z','Z1'])}),
 'Controlled Buffer':('Gates',lambda r,W:{'facing':r.choice(F),'width':W,'control':r.choice(['left','right'])}),
 'Controlled Inverter':('Gates',lambda r,W:{'facing':r.choice(F),'width':W,'control':r.choice(['left','right']),'size':r.choice(['20','30'])}),
 'Multiplexer':('Plexers',lambda r,W:{**plex(r,W),'size':r.choice(['20','40'])}),
 'Demultiplexer':('Plexers',lambda r,W:{**plex(r,W),'tristate':b(r)}),
 'Decoder':('Plexers',lambda r,W:{**plex(r),'tristate':b(r)}),
 'Priority Encoder':('Plexers',lambda r,W:{'facing':r.choice(F),'select':str(r.randint(1,4)),'disabled':r.choice(['0','Z'])}),
 'BitSelector':('Plexers',lambda r,W:{'facing':r.choice(F),'width':W,'group':str(r.choice([1,1,2,3,4,8])),'selloc':r.choice(['tr','bl'])}),
 'Adder':('Arithmetic',lambda r,W:{'width':W}),'Subtractor':('Arithmetic',lambda r,W:{'width':W}),
 'Multiplier':('Arithmetic',lambda r,W:{'width':W,'mode':r.choice(['unsigned','twosComplement','signedUnsigned'])}),
 'Divider':('Arithmetic',lambda r,W:{'width':W,'mode':r.choice(['unsigned','twosComplement'])}),
 'Negator':('Arithmetic',lambda r,W:{'width':W}),'Absolute':('Arithmetic',lambda r,W:{'width':W}),
 'Comparator':('Arithmetic',lambda r,W:{'width':W,**({'mode':r.choice(['unsigned','twosComplement'])} if r.random()<.8 else {})}),
 'MinMax':('Arithmetic',lambda r,W:{'width':W,**({'mode':r.choice(['unsigned','twosComplement'])} if r.random()<.8 else {})}),
 'Shifter':('Arithmetic',lambda r,W:{'width':W,'shift':r.choice(['ll','lr','ar','rl','rr'])}),
 'BitAdder':('Arithmetic',lambda r,W:{'width':W,'inputs':str(r.randint(1,7))}),
 'BitFinder':('Arithmetic',lambda r,W:{'width':W,'type':r.choice(['low1','high1','low0','high0'])}),
 'Bit Extender':('Wiring',lambda r,W:{'in_width':W,'out_width':w(r),'type':r.choice(['zero','one','sign','input'])}),
 'Transistor':('Wiring',lambda r,W:{'type':r.choice('pn'),'facing':r.choice(F),'selloc':r.choice(['tr','bl']),'width':W}),
 'Transmission Gate':('Wiring',lambda r,W:{'facing':r.choice(F),'selloc':r.choice(['tr','bl']),'width':W}),
 'Constant':('Wiring',lambda r,W:{'facing':r.choice(F),'width':W,'value':'0x%x'%r.getrandbits(int(W))}),
 'Splitter':('Wiring',lambda r,W:split(r,W)),
 'Ground':('Wiring',lambda r,W:{'width':W}),'Power':('Wiring',lambda r,W:{'width':W}),
 'Pull Resistor':('Wiring',lambda r,W:{'pull':r.choice('01X')}),
 'D Flip-Flop':('Memory',lambda r,W:{'trigger':r.choice(['rising','falling','high','low']),'appearance':app(r)}),
 'T Flip-Flop':('Memory',lambda r,W:{'trigger':r.choice(['rising','falling']),'appearance':app(r)}),
 'J-K Flip-Flop':('Memory',lambda r,W:{'trigger':r.choice(['rising','falling']),'appearance':app(r)}),
 'S-R Flip-Flop':('Memory',lambda r,W:{'trigger':r.choice(['rising','falling','high','low']),'appearance':app(r)}),
 'Register':('Memory',lambda r,W:{'width':W,'trigger':r.choice(['rising','falling','high','low']),'appearance':app(r)}),
 'Counter':('Memory',lambda r,W:{'width':W,'max':'0x%x'%r.getrandbits(int(W)),'trigger':r.choice(['rising','falling']),'ongoal':r.choice(['wrap','stay','continue','load']),'appearance':app(r)}),
 'Shift Register':('Memory',lambda r,W:{'width':W,'length':str(r.randint(1,9)),'parallel':b(r),'trigger':r.choice(['rising','falling']),'appearance':app(r)}),
 'Random':('Memory',lambda r,W:{'width':W,'seed':str(r.randint(1,10**6)),'trigger':r.choice(['rising','falling']),'appearance':app(r)}),
 'RAM':('Memory',lambda r,W:ram(r)),'ROM':('Memory',lambda r,W:rom(r)),
}
SEQ={'D Flip-Flop','T Flip-Flop','J-K Flip-Flop','S-R Flip-Flop','Register','Counter','Shift Register','Random','RAM'}
from xml.sax.saxutils import quoteattr as q
def comp(lib,name,x,y,a):
    s='    <comp %sloc="(%d,%d)" name=%s>\n'%('' if lib is None else 'lib="%d" '%LIBS[lib],x,y,q(name))
    for k,v in a.items(): s+='      <a name=%s val=%s/>\n'%(q(k),q(str(v).replace('\n','\n')))if'\n'not in str(v) else '      <a name="%s">%s</a>\n'%(k,v)
    return s+'    </comp>\n'
def wire(x1,y1,x2,y2): return '    <wire from="(%d,%d)" to="(%d,%d)"/>\n'%(x1,y1,x2,y2)
def project(circs,opts='',ver='4.0.0'):
    """circs: [(name, attrs, body)]"""
    s='<?xml version="1.0" encoding="UTF-8" standalone="no"?>\n<project source="%s" version="1.0">\n'%ver
    for l,i in LIBS.items(): s+='  <lib desc="#%s" name="%d"/>\n'%(l,i)
    s+='  <main name="main"/>\n'+opts
    for n,a,body in circs:
        s+='  <circuit name=%s>\n'%q(n)+''.join('    <a name="%s" val=%s/>\n'%(k,q(v)) for k,v in a.items())+body+'  </circuit>\n'
    return s+'</project>\n'
RUST=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../target/release/logisim-core')
def ports(path):
    """{circuit: {(name,x,y): [(x,y,dir,width)]}}"""
    out=subprocess.run([RUST,'--dump-ports',path],capture_output=True,text=True)
    assert out.returncode==0,out.stderr
    import re
    d={}
    for l in out.stdout.splitlines():
        m=re.match(r'(\S+) (.*) \((-?\d+),(-?\d+)\):(.*)$',l)
        ps=[tuple(int(g) if i!=2 else g for i,g in enumerate(re.match(r'\((-?\d+),(-?\d+)\)(.)(\d+)',p).groups())) for p in m[5].split()]
        d.setdefault(m[1],{}).setdefault((m[2],int(m[3]),int(m[4])),ps)
    return d
