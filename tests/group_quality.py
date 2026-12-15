"""Public synthetic oracle: exact membership AND amounts by family."""
from arithfold.engine import reconcile

for family, legs, amounts in [
    ('one-to-many',[('I',100),('P',40),('P',60)],[100,40,60]),
    ('many-to-one',[('I',30),('I',70),('P',100)],[30,70,100]),
    ('many-to-many',[('I',20),('I',80),('P',45),('P',55)],[20,80,45,55]),
    ('partial',[('I',100),('P',50)],[50,50]),
    ('payout',[('S',1000),('F',25),('R',50),('D',925)],[1000,25,50,925])]:
    records=[]
    labels=[]
    for i in range(200):
        keys=[]
        for side,value in legs:
            key=len(records)+1
            keys.append(key)
            records.append(dict(id=key,side=side,residual=value,currency='USD',ref=f'P{i}'))
        labels.append((keys,amounts))
    results=reconcile(records,{},False)
    matched=sum(any((g['members'],g['amounts'])==label for g in r['groups']) for r,label in zip(results,labels))
    print(family,matched,len(labels),'review coverage')
    assert len(results)==matched==len(labels) and all(r['state']=='review' for r in results)
