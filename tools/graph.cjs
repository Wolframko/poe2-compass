const t=require('../scratch/tree.json'),nodes=t.nodes, ns=Object.values(nodes)
for(let n of ns){n.edges=new Set();let g=t.groups[n.group-1]; if(!g)continue
let a=t.constants.orbitAnglesByOrbit[n.orbit][n.orbitIndex],r=t.constants.orbitRadii[n.orbit]
n.xy=[Math.round(g.x+Math.sin(a)*r), Math.round(g.y-Math.cos(a)*r)]}
for(let n of ns)for(let {id} of n.connections||[])if(nodes[id]){n.edges.add(nodes[id]);nodes[id].edges.add(n)}
function tree(cls,roots){
 let start=ns.find(n=>n.classesStart?.includes(cls)), paths=new Map((roots||[start]).map(n=>[n,[]]))
 for(let [n,path] of paths){
 for(let m of n.edges)if(!paths.has(m)&&!m.classesStart&&!m.ascendancyName&&!m.isOnlyImage&&!m.isMultipleChoiceOption&&!m.isOnlyWeaponSet&&m.stringId&&m.xy)
 paths.set(m,[...path,m])
 }
 return paths
}
function info(cls,m){return m.options?.[cls]||m}
if(require.main===module) for(let cls of process.argv.slice(2)){
let paths=tree(cls);console.log(cls,paths.size)
for(let [m,path] of paths)if(path.length<=1||m.isNotable&&path.length<=20)console.log(path.length,m.skill,info(cls,m).name)
}
module.exports={nodes,tree,info,t}

