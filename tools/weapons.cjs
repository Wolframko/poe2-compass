// Path of Building Community for PoE 2, v0.27.0, Data/Bases. Game data © Grinding Gear Games.
const fs=require('fs')
const bases={}
for(const slot of ['talisman','bow','crossbow','mace','sword','dagger','axe','staff','wand','sceptre','flail','spear','traptool','shield','focus','quiver','claw']){
 const data=fs.readFileSync('.deps/PoB2/Data/Bases/'+slot+'.lua','utf8')
 for(const entry of data.split('itemBases["').slice(1)){
  const name=entry.match(/\bname = "([^"]+)"/)?.[1],type=entry.match(/\btype = "([^"]+)"/)?.[1]
  if(!name||!type)continue
  const val=k=>+(entry.match(new RegExp('\\b'+k+' = ([0-9.]+)'))?.[1]||0)
  const id=entry.split('"]')[0]
  bases[id]=[name,type,val('PhysicalMin'),val('PhysicalMax'),val('AttackRateBase')]
 }
}
fs.writeFileSync('data/weapons.json',JSON.stringify(bases))
console.log(Object.keys(bases).length,new Set(Object.values(bases).map(x=>x[1])))
