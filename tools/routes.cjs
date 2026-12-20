// Input: PathOfBuildingCommunity/PathOfBuilding-PoE2, src/TreeData/1_0/tree.json and src/Data/Gems.lua
const {nodes,tree,info,t}=require('./graph.cjs'),fs=require('node:fs'),assert=require('node:assert')
const gems=fs.readFileSync('scratch/Gems.lua','utf8')
const choices=[
 ['Druid','Druid1',[50084,28446,12430,17584,6898,30704,63209,36602,18465,17655,64299,48305,8406,5692,35708,2863,37629,41338,28950,21784,55375,20289,3348,49214,61703,17260,32353,13505,14761],['LunarAssault','WolfPounce','WolfArcticHowl','WolfShred']],
 ['Ranger','Ranger1',[28992,42781,50795,35987,32683,30341,19337,30132,60764,47560,20831,38329],['IceShot','HeraldOfIce','LightningArrow','LightningRod']],
 ['Shadow','Shadow2',[49220,34233,48198,62984,53287,63659,29726,1403,65256,37688],['ConcussiveTrap','FreezingTrap','ClusterTrap','NullTrap']],
 ['Duelist','Duelist1',[44605,38888,50609,56910,41210,44836,41512,27290,59263,46565,5710],['Cyclone','ChargedSlash','BloodiedBlade','Engage']],
 ['Witch','Witch1',[51184,17973,3823,2254,5777,55180,61026,38972,33240,54814,14945,9642],['SkeletalArsonist','SkeletalSniper','PainOffering','SkeletalCleric']],
 ['Mercenary','Mercenary3',[44605,11037,48006,56910,50609,14602,58714,17882,65468,38570,44836,29514],['ExplosiveGrenade','FlashGrenade','OilGrenade','ExplosiveShot']]
]
let result={}
for(let [cls,asc,goals,skills] of choices){
 const start=[...tree(cls).keys()][0], used=[start], steps=[]
 assert(t.classes.find(c=>c.name===cls).ascendancies.some(a=>a.internalId===asc))
 for(let goal of goals){
 const path=tree(cls,used).get(nodes[goal]);assert(path,goal)
 for(let m of path){
 const parent=used.findIndex(u=>m.edges.has(u));assert(parent>=0)
 assert(t.groups[m.group-1].nodes.includes(m.skill)&&m.stringId&&!m.isKeystone&&!m.unlockConstraint&&!m.variantRequirement&&!m.isQuestReward)
 let n=info(cls,m)
 used.push(m)
 steps.push({id:m.stringId,hash:m.skill,name:n.name,xy:m.xy,parent,texture:(t.ddsCoords['skills_128_128_BC1.dds.zst'][n.icon||m.icon]||-(t.ddsCoords['skills_64_64_BC1.dds.zst'][n.icon||m.icon]||0)),major:!!(m.isNotable||n.isNotable)})
 }}
 assert.equal(new Set(steps.map(s=>s.id)).size,steps.length)
 console.log(cls,steps.length,steps.map(s=>s.name).join(' · '))
 result[asc]={start:start.xy,steps,skills:skills.map(id=>{
 const section=gems.split('["Metadata/Items/Gems/SkillGem'+id+'"] = {').at(-1).split('\n\t},')[0]
 return section.match(/gameId = "([^"]+)"/)[1]})}
}
fs.writeFileSync('data/routes.json',JSON.stringify(result,null,2)+'\n')
