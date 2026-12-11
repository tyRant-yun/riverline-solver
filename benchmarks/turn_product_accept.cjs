// Run with the product checkout's tsx. Exercises existing runtime code without modifying the product.
const { pathToFileURL }=require('node:url')
const fs=require('node:fs')
const path=require('node:path')
const assert=require('node:assert/strict')

;(async()=>{
  const dir=path.resolve(process.argv[2])
  const url=s=>pathToFileURL(path.join(dir,s)).href
  const {completeNodePage}=await import(url('runtime/analysis/complete-node-page.ts'))
  const {projectTurnPage,turnSelection}=await import(url('runtime/analysis/turn-query.ts'))
  const {generalPostflopPageSchema}=await import(url('contracts/solver/general-postflop.ts'))
  const handCards=h=>[h.slice(0,2),h.slice(2)]
  const close=(a,b)=>assert.ok(Math.abs(a-b)<1e-9,`numeric mismatch ${a} != ${b}`)
  for(const f of JSON.parse(fs.readFileSync(process.argv[3],'utf8'))){
    const byPath=new Map(f.nodes.map(n=>[JSON.stringify(n.path),n]))
    let pages=0, rows=0, dead=0, chances=0, live=0
    assert.equal(byPath.size,f.nodes.length)
    for(const n of f.nodes){
      if(n.kind==='chance'){
        chances++
        assert.equal(n.chanceCards.length,48)
        const probs=n.chanceCards.map(x=>x.probability)
        if(probs.every(p=>p!==null)) close(probs.reduce((a,b)=>a+b,0),1)
        else assert.ok(probs.every(p=>p===null))
        for(const {card} of n.chanceCards){
          const child=byPath.get(JSON.stringify([...n.path,{kind:'deal',card}]))
          assert.deepEqual(child.board,[...n.board,card])
        }
      }
      for(const player of [0,1]){
        const a={player,combos:n.privateCards[player],offset:0,limit:100}
        const s=turnSelection(f,n.privateCards,a)
        const validated=generalPostflopPageSchema.parse(completeNodePage(n,8,s.selection))
        const p=projectTurnPage({ref:{id:'fixture',version:1},metricDefinition:{}},f,a,s,validated)
        assert.equal(p.items.length,n.privateCards[player].length)
        assert.deepEqual(p.node.actions,n.actions)
        assert.deepEqual(p.node.board,n.board)
        assert.equal(p.node.actor,n.player)
        for(const row of p.items){
          if(handCards(row.combo).some(c=>n.board.includes(c))){
            assert.equal(row.availability,'dead')
            assert.equal(row.equity,null)
            assert.equal(row.allocation,null)
            dead++
          } else if(row.availability==='available'){
            live++
            assert.ok(Number.isFinite(row.equity)&&Number.isFinite(row.evBb))
            if(n.player===player){
              close(row.allocation.reduce((x,y)=>x+y,0),1)
              close(row.allocation.reduce((x,v,i)=>x+v*row.actionEvBb[i],0),row.evBb)
            } else assert.equal(row.allocation,null)
          }
        }
        rows+=p.items.length;pages++
      }
    }
    assert.ok(chances && dead && live)
    console.log(JSON.stringify({case:f.case,nodes:f.nodes.length,pages,rows,live,dead,chances}))
  }
})().catch(e=>{console.error(e);process.exitCode=1})
