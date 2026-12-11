import path from "node:path";
import {pathToFileURL} from "node:url";
import {reopenTurn} from "./turn_job_probe.mjs";

// A read-only workbench projection probe. It does not replace the product's
// model or disk store, and never loads or calls a native legacy query worker.
export async function openProjectedStudy({productRoot,outputRoot,id,args}) {
  if(!path.isAbsolute(productRoot)) throw Error("absolute product root required");
  const url=name=>pathToFileURL(path.join(productRoot,name)).href;
  const [loaded,complete,view,contract] = await Promise.all([
    reopenTurn(outputRoot,id,args),
    import(url("runtime/analysis/complete-node-page.ts")),
    import(url("runtime/analysis/turn-query.ts")),
    import(url("contracts/solver/general-postflop.ts")),
  ]);
  const input=loaded.cases[0];
  const byPath=new Map(input.nodes.map(n=>[JSON.stringify(n.path),n]));
  if(byPath.size!==input.nodes.length) throw Error("duplicate snapshot paths");
  const solution={ref:{id,version:1,contentHash:loaded.manifest.archiveSha256},metricDefinition:{}};
  return {
    manifest:loaded.manifest,
    query({path=[],player=0,combos,offset=0,limit=50}={}) {
      if(!(player===0||player===1)||!Number.isInteger(offset)||offset<0||!Number.isInteger(limit)||limit<1||limit>100)
        throw Error("invalid query");
      const node=byPath.get(JSON.stringify(path));
      if(!node) throw Error("path not in saved study");
      const req={path,player,combos,offset,limit};
      const s=view.turnSelection(input,node.privateCards,req);
      const page=contract.generalPostflopPageSchema.parse(complete.completeNodePage(node,8,s.selection));
      return view.projectTurnPage(solution,input,req,s,page);
    }
  };
}
