"""Rebuild the public index from a selected ResourceExtractor XML export and EID tables.
Usage: python tools/build_encyclopedia.py --xml <resources> --eid <EID dir>
The two inputs contain public definitions only. Never execute mod code.
"""
import argparse
import collections
import json
from pathlib import Path
import re
import xml.etree.ElementTree as ET

parser = argparse.ArgumentParser()
parser.add_argument("--xml", type=Path, required=True)
parser.add_argument("--eid", type=Path, required=True)
args = parser.parse_args()
data = Path(__file__).resolve().parents[1] / "data"
wiki = "https://isaac.huijiwiki.com/wiki/"
def load(name):
    return json.loads((data/name).read_text(encoding="utf-8-sig"))
def save(name, obj):
    (data/name).write_text(json.dumps(obj, ensure_ascii=False, indent=1 if name=="offline_catalog.json" else 2) + "\n",encoding="utf8",newline="\n")
def xml(name):
    return ET.parse(args.xml/name).getroot()
def eid(name):
    return (args.eid/name).read_text(encoding="utf-8-sig")
def clean(s):
    s = re.sub(r'\{\{(Collectible|Trinket|Card)(\d+)}}',lambda m:{"Collectible":"C","Trinket":"T","Card":"K"}[m[1]]+m[2],s)
    return re.sub(r'\{\{[^}]+}}','',s).replace('#',' · ').replace('\\n',' ').strip()

catalog=load("offline_catalog.json")
items={i['id']:i for i in catalog['items']}
achs={i['id']:i for i in catalog['achievements']}
strings={key.get("name"):(key[3].text or key[0].text or "") for cat in xml("stringtable.sta") if cat.tag=="category" for key in cat if len(key)>3}
def zh(s):
    return strings.get(s.lstrip("#"),s.lstrip("#"))
meta={int(x.get('id')):x for x in xml('items_metadata.xml') if x.tag=='item'}
cfg={int(x.get('id')):x for x in xml('items.xml') if x.tag in ['active','passive','familiar']}
pool_names="宝箱房 商店 头目房 恶魔房 天使房 隐藏房 图书馆 猜壳游戏 金箱子 红箱子 乞丐 恶魔乞丐 诅咒房 钥匙乞丐 电池乞丐 妈妈的箱子 贪婪宝箱房 贪婪头目房 贪婪商店 贪婪诅咒房 贪婪恶魔房 贪婪天使房 贪婪隐藏房 抓娃娃机 究极隐藏房 炸弹乞丐 星象房 旧箱子 宝宝商店 木箱子 腐烂乞丐".split()
pool_ids="treasure shop boss devil angel secret library shellGame goldenChest redChest beggar demonBeggar curse keyMaster batteryBum momsChest greedTreasure greedBoss greedShop greedCurse greedDevil greedAngel greedSecret craneGame ultraSecret bombBum planetarium oldChest babyShop woodenChest rottenBeggar".split()
pools=[]
weights=collections.defaultdict(dict)
for pool in xml('itempools.xml'):
    index=pool_ids.index(pool.get('Name'))
    assert index==len(pools)
    rows=[]
    for it in pool:
        k=int(it.get('Id'));w=float(it.get('Weight','1'))
        if k in items:
            weights[k][pool_names[index]]=w
            rows.append([k,w])
    pools.append(rows)
assert len(pools)==31 and len(weights)>650
for k,it in items.items():
    it['pools']=list(weights[k])
    assert it['quality_rep_plus']==int(meta[k].get('quality'))
for challenge in xml('challenges.xml'):
    ids=[int(v) for v in re.findall('[0-9]+',challenge.get('achievements','')) if v]
    if not ids or any(i not in achs for i in ids):continue
    for a in achs.values():
        if a['name_zh'].startswith("解锁挑战 #"+challenge.get('id')+" "):
            a.update(unlock_method_zh='前置成就 · '+'、'.join(f"#{i} {achs[i]['name_zh']}" for i in ids),verification_status="verified")
            a['sources']=[dict(kind='game',label='challenges.xml · achievements',url=wiki+'挑战')]
# The challenge entry condition and the reward granted on completion are independent.
# Checked against the PC Repentance+ achievements table, including the 29/30 swap.
challenge_rewards=[89,90,91,92,93,94,120,96,97,98,99,100,60,63,101,102,103,104,62,95,
                   224,225,226,227,228,229,230,231,232,233,331,332,333,334,335,517,518,519,520,521,522,531,532,533,538]
methods={
 275:'向贪婪捐款机累计捐入 999 枚硬币',320:'击败死寂',321:'在胜利圈击败羔羊，完成第 1 圈',322:'取得 3 连胜',
 323:'每局换用不同角色取得 5 连胜。部分版本及难度组合可缩短要求，请按游戏内结果核对',
 324:'补齐怪物图鉴中的遭遇记录。部分版本对特殊实体的计数有差别',325:'参加 31 次每日挑战，无需连续或全部获胜',
 326:'在 20 分钟内击败羔羊',327:'全局不拾取心、硬币和炸弹并击败羔羊',328:'电脑版连续重开 7 次',
 329:'地下室之后，以总计半颗心的状态通过同一章的两层，可使用游魂',330:'一局内取得 50 件道具，重复的被动道具也计入',
 336:'每日挑战连续获胜 5 次，允许间隔未参加的日期',337:'完成 3 圈胜利圈，每圈均击败羔羊',
 339:'忏悔版本需解锁至少 402 项成就并在图鉴收集至少 510 件道具。早期版本的要求不同',
 358:'拾取小电池为主动道具充能 20 次',359:'在床上睡一次',360:'在胜利圈击败羔羊并完成第 2 圈',
 361:'使角色体型增至初始大小的 3 倍，所需次数随增大效果而异',362:'累计使用卡牌或符文 20 次',
 363:'图鉴收集损坏的怀表和怀表',370:'取得钥匙碎片 1 和 2',375:'累计炸开门或隐藏房墙壁 50 次',
 381:'图鉴收集蓄电池、9 伏特和车载电池',388:'同时拥有 20 只蓝苍蝇',389:'已具有追踪眼泪时使用魔术师卡或心灵感应傻瓜式教程',
 406:'一局中取得 3 件带星象标签的道具，同时解锁星象房',408:'击败塞壬后炸碎她留下的头骨',
 523:'使电池乞丐累计给出 5 次道具',545:'累计击杀 10 个电池乞丐'}
for number,reward in enumerate(challenge_rewards,1):
    methods[reward]=f'完成挑战 #{number}'
    achs[reward].update(character_id=None,mark_kind=None,is_hard_only=False)
source=dict(kind='wiki',label='Isaac Wiki · Achievements · PC',url='https://bindingofisaacrebirth.wiki.gg/wiki/Achievements')
for aid in [318,392]:
    achs[aid]['is_hard_only']=True
    methods[aid]='使用'+('亚玻伦' if aid==318 else '遗骸')+'在困难模式击败妈妈的心或它还活着'
for aid,method in methods.items():
    a=achs[aid]
    a.update(unlock_method_zh=method,verification_status='verified')
    if source not in a['sources']:a['sources'].append(source)
for obj in catalog['items']+catalog['unlockables']:
    k=obj.get('achievement_id')
    if k in methods:
        for key in ['unlock_method_zh','verification_status','character_id','mark_kind']:
            if key in obj: obj[key]=achs[k][key]
        if 'sources' in obj and source not in obj['sources']:obj['sources'].append(source)
catalog['meta'].update(updated_at='2026-12-25T16:00:00+08:00',schema_version=2,data_version='1.0 · Rep+ · XML 交叉校验',source_summary='忏悔+ 官方 XML / 中文词库 · REPENTOGON · 灰机 Wiki · EID')
descs=collections.defaultdict(dict)
forms={}
for version in ['ab+','rep','rep+']:
    t=eid('descriptions/'+version+'/zh_cn.lua')
    for block in re.finditer(r'^(?:EID\.descriptions\[languageCode\]\.|local (?:rep)?)(collectibles|cards|pills|horsepills|trinkets)\s*=\s*\{(.*?)^\s*}',t,re.M|re.I|re.S):
        for m in re.finditer(r'\{\s*"(\d+)"\s*,\s*"([^"]*)"\s*,\s*"((?:[^"\\]|\\.)*)"',block[2]):
            descs[block[1].lower()][int(m[1])]=clean(m[3])
    for m in re.finditer(r'^\s*\["5\.100\.(\d+)"\]\s*=\s*"([0-9,]*)"',eid('descriptions/'+version+'/transformations.lua'),re.M):
        forms[int(m[1])]=[int(i) for i in m[2].split(',') if i]
# Read only plain Rep+ string/number literals. Ignore dynamic Lua expressions and
# triple-stack values. Do not infer a universal doubling rule from missing fields.
plus=eid('descriptions/rep+/zh_cn.lua')
def table(name):
    raw=plus.split('local '+name+' = {',1)[1].split('\n}',1)[0]
    return {int(k):v for k,v in re.findall(r'^\s*\[(\d+)\]\s*=\s*\{(.*?)\}\s*,?(?:\s*--.*)?$',raw,re.M)}
gold_mode=table("goldenTrinketData")
gold_desc={}
for tid,spec in table("goldenTrinketEffects").items():
    mode=gold_mode.get(tid,'')
    try: parts=[clean(str(x)) for x in json.loads('['+spec.strip().rstrip(',')+']')]
    except (ValueError,TypeError): continue
    if not parts or not parts[0]:continue
    if 'findReplace' in mode and len(parts)%3==0:
        text='、'.join(f'{parts[j]} → {parts[j+1]}' for j in range(0,len(parts),3) if parts[j] and parts[j+1] and parts[j]!=parts[j+1])
    elif 'append' in mode:text='额外效果 · '+parts[0]
    elif 'fullReplace' in mode:text=parts[0]
    else:continue
    if text and '>>' not in text:gold_desc[tid]=text
print('Rep+ golden trinkets',len(gold_desc))
book=[]
def add(cat,name,detail,key,aid=None,source="",members=None):
    book.append(dict(category=cat,name=name,detail=detail,key=key,achievement=aid,source=source or wiki+cat,items=members or []))
for x in xml("items.xml"):
    if x.tag!='trinket':continue
    i=int(x.get('id'))
    description=descs['trinkets'].get(i) or zh(x.get('description',''))
    if not description:description='效果待补充'
    if i in gold_desc:description+='  /  金饰品 · '+gold_desc[i]
    add('饰品',zh(x.get('name')),description,'T'+str(i),int(x.get('achievement','0')) or None,wiki+'T'+str(i))
for x in xml("pocketitems.xml"):
    pill=x.tag=='pilleffect'
    k=int(x.get("id")); key=('P' if pill else 'K')+str(k)
    if not pill and k==0:continue
    cat='胶囊' if pill else ('符文与魂石' if x.get('type')=='rune' else ('逆位牌' if x.get('type')=='tarot_reverse' else '卡牌'))
    description=descs['pills' if pill else 'cards'].get(k) or zh(x.get('description',''))
    if pill and k in descs['horsepills']:description+='  /  巨型 · '+descs['horsepills'][k]
    if x.get('mimiccharge'):description+='  /  模拟所需充能 '+x.get('mimiccharge')
    add(cat,zh(x.get('name')),description or '特殊消耗品',key,int(x.get('achievement','0')) or None,wiki+('胶囊' if pill else '卡牌和符文'))
for x in catalog['unlockables']:
    if x['category']=='pickup_other':add('掉落物',x['name_zh'],x['effect_zh']+' · '+x['unlock_method_zh'],x['id'],x['achievement_id'])
enemies=set()
for x in xml('entities2.xml'):
    i=int(x.get('id'));v=int(x.get('variant','0'));key=(i<<20)|(v<<8)
    if not (10<=i<1000 and x.get('name','').startswith('#')) or key in enemies:continue
    enemies.add(key)
    cat='首领' if x.get('boss')=='1' else '怪物'
    name=zh(x.get('name'))
    detail=f"实体 {i}.{v}  ·  基础生命 {x.get('baseHP','—')}  ·  楼层生命系数 {x.get('stageHP','—')}  ·  接触伤害 {x.get('collisionDamage','—')}"
    if x.get('champion')=='1':detail+='  ·  可有精英变种'
    add(cat,name,detail,'M'+str(key),source=wiki+name)
for k,name in strings.items():
    if re.fullmatch('SEED_[0-9]+',k):add('种子效果',name,'彩蛋效果 · 在特殊种子菜单查看，部分效果会禁用进度。','S'+k[5:],source=wiki+'种子')
endings='开场 制作人员 尾声 伊甸 橡胶水泥 绞索 铁丝衣架 一切都变得好可怕 吐根 实验性疗法 25美分 胎儿博士 小蓝人 它还活着 阴间 教堂 宝箱层 黑暗层 超级撒但 蓝子宫 贪婪模式 虚空 更贪婪模式 母亲 教条 祸兽'.split()
for x in xml('cutscenes.xml'):
    i=int(x.get('id'))
    add('结局与动画',endings[i-1],f"过场 {i} · {x.get('name')}",'E'+str(i),source=wiki+'结局')
for x in xml('babies.xml'):
    if x.get('achievement'):
        aid=int(x.get('achievement'));a=achs.get(aid)
        if a:add('合作宝宝',a['name_zh'],x.get('name')+' · '+a['unlock_method_zh'],'B'+x.get('id'),aid)
world=load('world.json')
groups='Guppy|Fun Guy|Beelzebub|Conjoined|Spun|Yes Mother?|Oh Crap|Bob|Leviathan|Seraphim|Super Bum|Bookworm|Spider Baby|Adult|Stompy|The Necromancer'.split('|')
for j,row in enumerate(world):
    if row['category']=='套装':
        gid=groups.index(row['name'].split('（')[-1].rstrip('）'))+1
        ids=[k for k,flags in forms.items() if gid in flags and k in items]
        if ids:row['items']=sorted(ids)
    add(row['category'],row['name'],row['detail'],'W'+str(j),source=row['source'],members=row['items'])
# Static metadata for the laboratory; the game uses distinct craftquality for selected items.
lua=eid('features/eid_data.lua')
def ints(key):
    return [int(a,16) for a in re.findall(r'0x[\da-fA-F]+',lua.split('EID.BoC.'+key+' = {',1)[1].split('\n}',1)[0].split('\n  }',1)[0])]
shifts=ints('ComponentShifts');values=ints('PickupValues')
assert len(shifts)>=90 and len(values)>=30
alphabet='!hsbegBr.oOQ/|%v^V123[(>?~'+'$'+'{4_'
recipes={','.join(map(str,sorted(alphabet.index(ch) for ch in x.get("input")))):int(x.get("output")) for x in xml("recipes.xml")}
lab=dict(weights=weights,pools=pools,quality={i:int(m.get('craftquality',m.get('quality'))) for i,m in meta.items() if i in items},
         shifts=[shifts[i:i+3] for i in range(0,90,3)],values=values[:30],recipes=recipes,
         charge={i:cfg[i].get('maxcharges','0') for i in items if cfg[i].tag=='active'},
         tags={i:meta[i].get('tags','').split() for i in items})
assert len(set(r['key'] for r in book))==len(book)
save('encyclopedia.json',book)
save('lab.json',lab)
save('offline_catalog.json',catalog)
print('Tables',dict(collections.Counter(x['category'] for x in book)))
print('Effects',dict((k,len(v)) for k,v in descs.items()),'pools',len(weights),'fixed',len(recipes))
print('Pending achievements',sum(a['verification_status']!='verified' for a in achs.values()))
print('Sets',[(e['name'].split('（')[0],len(e['items'])) for e in book if e['category']=='套装'])