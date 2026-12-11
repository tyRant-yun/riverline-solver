"""Independent exact river-response fixture reached after turn check/check."""
from fractions import Fraction as F
from exact import DECK, deals, strength


def fixture():
    board = ("2c", "3d", "7h", "9s")
    pairs = tuple(deals(board, [{"AcAd": 1, "QcQd": 1}, {"KcKd": 1}]))
    normalizer = 44 * sum(w for _, _, w in pairs)
    honest = clairvoyant = F(0)
    for c in DECK:
        if c in board:
            continue
        rows = []
        for a, b, w in pairs:
            if c in a+b:
                continue
            x, y = strength(board+(c,)+b), strength(board+(c,)+a)
            rows.append((200*((x > y)-(x < y)), w))
        # One action after observing c, not a different action per opponent combo.
        honest += max(sum(p*w for p,w in rows), -100*sum(w for _,w in rows))
        clairvoyant += sum(max(p, -100)*w for p,w in rows)
    return honest / normalizer, clairvoyant / normalizer


if __name__ == "__main__":
    result = fixture()
    if result != (F(75, 11), F(50)):
        raise RuntimeError(f"unexpected exact result: {result}")
    print(f"IP BR = {result[0]}; illegal clairvoyant BR = {result[1]} centibb")

def audit_snapshot(path, target_cbb=F(1,5)):
    """Re-open Rust truth artifact; use the five-card oracle and exact rational arithmetic."""
    from collections import defaultdict
    from functools import lru_cache
    from pathlib import Path
    rows=defaultdict(list)
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        kind,*values=line.split("\t")
        rows[kind].append(values)
    def card(c):
        i=int(c)
        if not 0<=i<52:
            raise ValueError("invalid card")
        return "23456789TJQKA"[i//4]+"cdhs"[i%4]
    board=tuple(card(c[0]) for c in rows["board"])
    is_river=bool(rows["river-policy"])
    header="river-policy" if is_river else "turn-policy"
    version=("2",) if is_river else ("1","2")
    size=5 if is_river else 4
    if len(board)!=size or len(set(board))!=size or len(rows[header])!=1 or rows[header][0][0] not in version:
        raise ValueError("invalid header")
    if is_river and (rows["turn-policy"] or rows["chance"] or rows["deal"] or
                     any(street!="river" for _,street,_ in rows["act"]) or
                     any(card(c)!=board[-1] for _,c,_ in rows["show"])):
        raise ValueError("standalone river contains invalid chance, street, or board")
    hands=[[],[]]
    for p,h,name,w in rows["hand"]:
        p=int(p)
        if int(h)!=len(hands[p]):
            raise ValueError("hand index gap")
        hands[p].append(((name[:2],name[2:]),F(w)))
    pairs={ (i,j):a+b for i,(a,_) in enumerate(hands[0])
                     for j,(b,_) in enumerate(hands[1])
                     if len(set(board+a+b))==size+4 }
    @lru_cache(None)
    def result(h0,h1,c):
        a,b=pairs[h0,h1][:2], pairs[h0,h1][2:]
        public=board if is_river else board+(c,)
        v,w=strength(public+a),strength(public+b)
        return (v>w)-(v<w)
    actions=defaultdict(list)
    chance=defaultdict(dict)
    policies={}
    for n,k,*label in rows["action"]: actions[int(n)].append(int(k))
    for n,c,k in rows["deal"]:
        n,c,k=int(n),card(c),int(k)
        if c in chance[n]: raise ValueError("duplicate public chance card")
        chance[n][c]=k
    for n,h,*ps in rows["policy"]:
        key=int(n),int(h)
        nums=tuple(F(p) for p in ps)
        if key in policies or len(nums)!=len(actions[key[0]]) or min(nums)<0 or abs(sum(nums)-1)>F(1,10**12):
            raise ValueError("invalid policy")
        policies[key]=nums
    actor={int(n):int(p) for n,_,p in rows["act"]}
    fold={int(n):(int(p),F(amt)) for n,p,amt in rows["fold"]}
    show={int(n):(card(c),F(amt)) for n,c,amt in rows["show"]}
    for mapping in chance.values():
        if set(mapping)!=set(DECK)-set(board):
            raise ValueError("incomplete public river coverage")
    if not is_river and not all(any(street==s and len(actions[int(n)])>1 for n,street,_ in rows["act"])
               for s in ("turn","river")):
        raise ValueError("expected betting on both streets")
    # Hero's physical hand is fixed here; the opponent posterior is a vector.
    # A BR chooses one action over that entire conditional posterior.
    def sweep(n,hero,h,villain,best):
        if not villain:
            return F(0)
        def key(v):
            return (h,v) if hero==0 else (v,h)
        if n in show:
            c,amt=show[n]
            if any(c in pairs[key(v)] for v,_ in villain):
                raise ValueError("blocked river passed to showdown")
            sign=1 if hero==0 else -1
            return sign*amt*sum(w*result(*key(v),c) for v,w in villain)
        if n in fold:
            p,amt=fold[n]
            return (-1 if hero==p else 1)*amt*sum(w for _,w in villain)
        if n in chance:
            for v,_ in villain:
                if sum(c not in pairs[key(v)] for c in chance[n])!=44:
                    raise ValueError("not exactly 44 rivers")
            return sum(sweep(k,hero,h,[(v,w/44) for v,w in villain if c not in pairs[key(v)]],best)
                       for c,k in chance[n].items())
        edges=actions[n]
        if actor[n]==hero:
            vals=[sweep(k,hero,h,villain,best) for k in edges]
            return max(vals) if best else sum(p*x for p,x in zip(policies[n,h],vals))
        return sum(sweep(k,hero,h,[(v,w*policies[n,v][a]) for v,w in villain if policies[n,v][a]],best)
                   for a,k in enumerate(edges))
    mass=sum(hands[0][a][1]*hands[1][b][1] for a,b in pairs)
    def evaluate(best):
        final=[]
        for hero in (0,1):
            v=F(0)
            for h,(_,w) in enumerate(hands[hero]):
                villain=[(i,w2) for i,(_,w2) in enumerate(hands[1-hero])
                         if ((h,i) if hero==0 else (i,h)) in pairs]
                v+=w*sweep(0,hero,h,villain,best)
            final.append(v/mass)
        return final
    ev=evaluate(False)
    br=evaluate(True)
    quality=sum(br)/2
    expected=list(map(F,rows["values"][0]))
    got=ev+br+[quality]
    if max(abs(x-y) for x,y in zip(expected,got))>F(1,10**9) or abs(sum(ev))>F(1,10**9):
        raise ValueError("reopened snapshot evaluation differs")
    if not 0<=quality<=target_cbb:
        raise ValueError(f"snapshot misses explicit quality target {target_cbb} centibb")
    print(("Standalone river" if is_river else "Turn/river")+" snapshot: rounds =", rows[header][0][1],
          "; EV/BR/half NashConv (cbb) =",[round(float(x),12) for x in got],
          "; independently read policy rows =",len(policies))


if __name__=="__main__":
    import sys
    if len(sys.argv)>1:
        audit_snapshot(sys.argv[1], F(sys.argv[2]) if len(sys.argv)>2 else F(1,5))
