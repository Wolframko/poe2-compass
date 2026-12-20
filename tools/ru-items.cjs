// Exiled Exchange 2, MIT (see pob-headless/EE-LICENSE.txt).
// Input: renderer/public/data/ru/{items,stats}.ndjson from Kvan7/Exiled-Exchange-2
// a025aebee21c7cda8076186806df482bba791204, saved as scratch/ru-*.ndjson.
const fs=require('fs')
function read(name) {
  return fs.readFileSync('scratch/ru-'+name+'.ndjson','utf8').trim().split('\n').map(JSON.parse)
}
const bases={}, stats={}, equipment={}
const slots=new Set('Amulet|Belt|Ring|Body Armour|Helmet|Gloves|Boots|Bow|Spear|Crossbow|Talisman|Staff|Warstaff|Shield|CrestShield|Targe|Focus|Buckler|Sceptre|Wand|One Hand Mace|Two Hand Mace|Two Hand Sword|One Hand Sword|Flail|One Hand Axe|Two Hand Axe|Quiver|Dagger|TrapTool'.split('|'))
for(const i of read('items')){
  if(i.namespace==='ITEM' && slots.has(i.craftable?.category) && i.refName && i.name){
    bases[i.name.toLowerCase()]=i.refName
    const cat=i.craftable.category
    equipment[i.refName]=({'Body Armour':1,Helmet:2,Gloves:3,Boots:4,Amulet:5,Ring:6,Belt:8})[cat] ?? (['Shield','CrestShield','Targe','Focus','Buckler','Quiver'].includes(cat)?9:0)
  }
}
for(const {ref,matchers,trade} of read('stats')) {
  if(!ref || /[\n{}\d]/.test(ref) || !trade?.ids || !Object.keys(trade.ids).some(k=>['implicit','explicit','rune','fractured','enchant','desecrated'].includes(k))) continue
  for(const m of matchers||[]){
    if(m.negate || !m.string || m.value!=null || /[\n{}\d]/.test(m.string) || m.string.split('#').length!==ref.split('#').length) continue
    const key=m.string.toLowerCase()
    stats[key]=key in stats && stats[key]!==ref ? '' : ref
  }
}
Object.assign(stats,{
 '#% повышение скорости атаки':'#% increased Attack Speed',
 '#% увеличение скорости атаки':'#% increased Attack Speed',
 '#% повышение скорости передвижения':'#% increased Movement Speed',
 '#% повышение скорости бега':'#% increased Movement Speed',
 '#% повышение брони':'#% increased Armour',
 '#% повышение уклонения':'#% increased Evasion Rating',
 '#% увеличение максимума энергетического щита':'#% increased maximum Energy Shield',
 '#% повышение шанса критического удара':'#% increased Critical Hit Chance',
 '#% повышение редкости найденных предметов':'#% increased Rarity of Items found',
 '# к меткости':'# to Accuracy Rating',
 '# к максимуму здоровья':'# to maximum Life',
 '# к максимуму маны':'# to maximum Mana',
})
console.log(Object.keys(bases).length,Object.keys(stats).length)
fs.writeFileSync('data/ru-gear.json',JSON.stringify({bases,stats,equipment}))
