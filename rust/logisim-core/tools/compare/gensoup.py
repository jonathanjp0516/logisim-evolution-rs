import sys; from gen import *
def make(seed):
    r=random.Random(seed+5*10**6); G=r.choice([12,18,24]); b=''; W=r.choice([1,1,2,4]); P=lambda:(100+10*r.randrange(G),100+10*r.randrange(G))
    nin=r.randint(1,4)
    items=[]; used=[]
    def Q():
        while True:
            x,y=P()
            if all(abs(x-a)+abs(y-c)>40 for a,c in used) or r.random()<.02 and (x,y) not in used and all(abs(x-a)!=abs(y-c) for a,c in used): used.append((x,y)); return x,y
    for i in range(nin): x,y=Q(); items.append(comp('Wiring','Pin',x,y,{'type':'input','label':'i%d'%i,'width':str(W if r.random()<.9 else 1),'facing':r.choice(F),**({'behavior':r.choice(['tristate','pullup','pulldown'])} if r.random()<.2 else {})}))
    for i in range(r.randint(2,3)): x,y=Q(); items.append(comp('Wiring','Pin',x,y,{'type':'output','label':'o%d'%i,'width':str(W if r.random()<.9 else r.randint(1,4)),'facing':r.choice(F)}))
    for i in range(r.randint(0,5)):
        x,y=P(); n=r.choice(['AND Gate','XOR Gate','NOT Gate','Splitter','Splitter','Tunnel','Tunnel','Pull Resistor','Controlled Buffer','Constant','Probe','NoConnect','Transistor'])
        if n=='Tunnel': items.append(comp('Wiring',n,x,y,{'label':r.choice([' t','t','u','']),'width':str(W)}))
        elif n=='Splitter': items.append(comp('Wiring',n,x,y,split(r,str(r.choice([W,2,4])))))
        elif n in('Probe','NoConnect'): items.append(comp('Wiring',n,x,y,{} if n=='Probe' else {'width':str(W)}))
        else: lib,fn=SPEC[n]; items.append(comp(lib,n,x,y,fn(r,str(W))))
    for i in range(r.randint(8,60)):
        x,y=P(); d=r.randint(1,G-1)*10
        if r.random()<.5: x2,y2=min(x+d,100+10*G),y
        else: x2,y2=x,min(y+d,100+10*G)
        if (x,y)!=(x2,y2): items.append(wire(x,y,x2,y2) if r.random()<.9 else wire(x2,y2,x,y))
    if r.random()<.5: r.shuffle(items)
    return project([('main',{},''.join(items))])
if __name__=='__main__':
    out,kind,lo,hi=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4])
    for i in range(lo,hi): open('%s/%s%05d.circ'%(out,kind,i),'w').write(make(i))
