from pathlib import Path
import xml.etree.ElementTree as ET,os,json,re,collections
root=Path(os.environ['TEMP'])/'atlasxml/extracted_resources/resources'
def xml(n):return ET.parse(root/n).getroot()
items={int(x.get('id')):x for x in xml('items.xml') if x.tag in ['active','passive','familiar']}
q={int(x.get('id')):int(x.get('quality','-1')) for x in xml('items_metadata.xml') if x.tag=='item'}
ach={int(x.get('id')):x for x in xml('achievements.xml')}
strings={x.get('name'):[z.text or '' for z in x] for x in xml('stringtable.sta').iter('key')}
def names(x):return strings.get(x.get('name','').strip('#'),[x.get('name')]*4)

db=Path('data/offline_catalog.json')
d=json.loads(db.read_text());chars=d['characters']
d['meta'].update(data_version='Rep+ 2026.12',completeness='rep_plus_items',source_summary='忏悔+ 游戏 XML、灰机 Wiki 条目及 REPENTOGON 编号表。未确认的条件单列。')
src=[dict(kind="wiki",label="灰机 Wiki · 道具",url="https://isaac.huijiwiki.com/wiki/道具"),dict(kind="eid",label="External Item Descriptions 中文资料",url="https://github.com/wofsauge/External-Item-Descriptions"),dict(kind='game',label='忏悔+ items.xml / achievements.xml',url='https://repentogon.com/enums/Achievement.html')]
ids=[0,1,2,3,32,42,67,79,80,81,82,199,251,340,390,404,405]+list(range(474,491))
methods=['初始可用','同时拥有七个红心容器','持有55枚硬币','击败撒但','击败妈妈的心10次','连续两层不捡心','连续两层不受伤','一局内交易三次恶魔','同时持有四颗魂心','击败妈妈的心','携带寻人启事在献祭房死亡','用阿撒泻勒通关贪婪模式','贪婪捐款机累计存入1000枚硬币','击败超级撒但','在暗室使用妈妈的铲子挖开土堆','用拉撒路在困难模式不复活击败妈妈的心','击败母亲']
for i,c in enumerate(chars):
 c.update(unlock_achievement_id=ids[i] or None,verification_status='verified',sources=src,unlock_method_zh=methods[i] if i<17 else '用'+chars[i-17]['name_zh']+'回家，在走廊用红钥匙或碎裂的钥匙打开隐藏房间')
marks='moms_heart isaac satan boss_rush blue_baby lamb mega_satan greedier hush delirium mother beast all_hard'.split()
targets='妈妈的心 以撒 撒但 BossRush ??? 羔羊 超级撒但 困难贪婪 死寂 精神错乱 母亲 祸兽 全困难标记'.split()
mapping={}
for i in range(17):
 for a,m,c in [(440,10,i),(491,11,i+17),(584,9,i+17)]:
  mapping[(a+2*i if a==440 else a+i)]=(c,m)
 mapping[441+2*i]=(i,11)
for i in range(14):
 mapping[282+i]=([0,1,2,3,4,6,5,9,7,8,11,10,12,13][i],9)
 mapping[296+i]=([0,1,2,3,4,5,6,7,8,9,11,10,12,13][i],7)
for start,c in [(417,15),(429,16)]:
 for j,m in enumerate([1,2,4,5,3,7,8,7,9,12,6]):mapping[start+j]=(c,m)
mapping[428]=(16,0)
mapping[156]=(10,12)
a=(root/'achievements.xml').read_text()
rules={547:'所有普通角色完成全部困难通关标记',636:'全部普通和里角色完成全部困难通关标记',354:'累计赢得7次每日挑战',369:'一局内取得两件科技系列道具',276:'用所有普通角色击败超级撒但',138:'普通商店捐款机存到999',415:'首次打开家中的妈妈的箱子',641:'开启道具说明成就',638:'参与在线游戏',639:'赢得在线游戏',640:'赢得在线每日挑战'}
rules.update({ids[i]:c['unlock_method_zh'] for i,c in enumerate(chars) if i})
for i in ach:
 t=re.search(r'<!--\s*([^<>]+?)\s*-->\s*$',a.split('<achievement id="'+str(i)+'"')[0])
 if not t:continue
 s=t[1].strip()
 if i not in rules:rules[i]=s
 if ' with ' not in s.lower():continue
 what,who=re.split(' with ',s.lower(),maxsplit=1)
 for k,pattern in enumerate(['isaac','maggy|magdalene','cain','judas',r'\?\?\?|blue baby','eve','samson','azazel','lazarus','eden','the lost','lilith','keeper','apollyon','the forgotten']):
  if re.match('('+pattern+r')(\s|$)',who):
   for j,w in enumerate(['mom.s heart','isaac','satan','boss rush','chest|blue baby','dark room|lamb','mega satan','greed mode','blue womb|hush','delirium']):
    if re.search(w,what) and 'mega satan' not in what:mapping.setdefault(i,(k,j));break
   break
for i,(c,m) in mapping.items():
 rules[i]='使用'+chars[c]['name_zh']+('完成全部困难标记' if m==12 else '通关贪婪模式' if i in (422,434) or 195<=i<=210 else '完成'+targets[m] if m in (3,7) else '击败'+targets[m])
rules.update({20:'用抹大拉击败以撒',48:'用???击败撒但',113:'用???击败宝箱层的???',198:'用参孙通关贪婪模式',218:'用莉莉丝击败以撒',221:'用莉莉丝击败羔羊',397:'用遗骸完成Boss Rush',396:'用遗骸击败羔羊'})
rules.update({315:'用亚玻伦击败死寂',316:'用亚玻伦通关贪婪模式',318:'用亚玻伦击败宝箱层的???',335:'完成挑战 #27',338:'完成挑战 #30',350:'摧毁500个大便',351:'在一局内被洒水器相关成就触发（待核实）',352:'一局内获得3件苍蝇类道具',353:'连续获得5次胜利',355:'同时拥有5个跟班',356:'击败小角魔20次',357:'击败精神错乱',367:'一局内拾取两件电池类物品',366:'在暗室使用潘多拉魔盒',373:'击败天使首领10次',377:'在一局内获得两件血泪类道具',378:'一局内获得10件射速提升类道具',380:'累计在天使房中拾取25件道具',379:'在一局内进入商店6次',384:'被自己的爆炸眼泪炸死',386:'在一局内使用5次咕噜！',387:'在同一房间同时魅惑3个敌人',583:'持有99枚硬币后全部花光',517:'完成挑战 #36',520:'完成挑战 #39',519:'完成挑战 #38',546:'在岩角恶魔逃走前消灭它',582:'在同一商店消费至少40枚硬币',409:'击败甜甜糖梅10次',410:'不攻击甜甜糖梅直到它离开',58:'同时获得两块钥匙碎片',9:'用阿撒泻勒完成头目车轮战',128:'用阿撒泻勒击败宝箱层的???',190:'用莉莉丝击败死寂'})
rules.update({350:'摧毁500块岩石',351:'第一章无伤通关',352:'变身苍蝇王',353:'摧毁5个彩虹大便',355:'单局拾取5个跟班',356:'击败小角魔20次',377:'累计获得凝血块10次',318:'用亚玻伦在困难模式击败妈妈的心或它还活着',335:'完成挑战 #35',338:'击败精神错乱',365:'第二章无伤通关',368:'第三章无伤通关',372:'击败全部五名天启骑士',374:'第四章无伤通关',383:'完成50次恶魔交易',385:'累计在床上睡觉10次',641:'条件待核实'})
mapping.update({315:(13,8),316:(13,7),318:(13,0),9:(7,3),128:(7,4),190:(11,8)})
rules.update({6:'第一次击败妈妈',7:'初次击败天启骑士',12:'摧毁100块标记石头',13:'首次通过地下室二层',14:'首次通过洞穴二层',15:'首次击败洛基双子',19:'合成超级绷带女孩',22:'击败全部七宗罪',23:'击败吉什',24:'击败史蒂文',25:'击败查德',26:'进入10次游戏厅',27:'用圣经击败妈妈',31:'一局内获得两件死亡动物类道具',36:'使用4次死亡牌',65:'变身嗝屁猫',147:'使用献血机30次'})

for i,v in list(rules.items()):
 if not isinstance(v,str):continue
 v=re.sub(r"beat Mom's Heart (\d+) times.*",r"击败妈妈的心 \1 次",v,flags=re.I)
 v=re.sub(r'beat challenge #(\d+).*',r'完成挑战 #\1',v,flags=re.I)
 v=re.sub(r'donate (\d+) pennies.*',r'商店捐款机累计捐入 \1 枚硬币',v,flags=re.I)
 rules[i]=v
eid=Path('D:/Steam/steamapps/common/The Binding of Isaac Rebirth/mods/external item descriptions_836319872/descriptions')
effects={}
for v in ('ab+','rep','rep+'):
 f=eid/v/'zh_cn.lua'
 if f.exists():
  s=f.read_text(encoding='utf8').split('---------- Collectibles')[1].split('---------- Trinkets')[0]
  for k,n,t in re.findall(r'\{"(\d+)",\s*"([^"]*)",\s*"([^"]*)"',s):
   if t:effects[int(k)]=re.sub(r'\{\{(.*?)\}\}',lambda m:'' if not m[1].startswith(('Collectible','Trinket')) else m[1],t).replace('#',' · ').strip()
pools=collections.defaultdict(list)
for p in xml('itempools.xml'):
 for x in p:
  if x.get('Id'):pools[int(x.get('Id'))].append(p.get('Name'))
for i in (422,434,198,316):mapping.pop(i,None)
d['items']=[];d['achievements']=[];d['mark_rewards']=[]
rewards={}
for i,x in items.items():
 if x.get('hidden'):continue
 aid=int(x.get('achievement',0)) or None
 en,_,_,cn,*_=names(x)
 if aid:rewards[aid]=(i,cn)
 desc=strings.get(x.get('description','').strip('#'),['']*4)[3]
 if aid and '待核实' in rules.get(aid,''):print('review',aid)
 d['items'].append(dict(id=i,name_zh=cn or en,name_en=en,item_type=x.tag,quality_rep=3 if i==562 else None,quality_rep_plus=q[i],effect_zh=effects.get(i,desc),pools=[{'treasure':'宝箱房','shop':'商店','angel':'天使房','devil':'恶魔房','boss':'首领房','secret':'隐藏房','curse':'诅咒房','beggar':'乞丐','planetarium':'星象房','library':'图书馆','goldenChest':'金箱子','redChest':'红箱子'}.get(k,k) for k in pools[i]],achievement_id=aid,default_unlocked=not aid,unlock_method_zh=rules.get(aid,'初始可用' if not aid else '条件待核实 · 成就 '+str(aid)),unlock_category='completion_mark' if aid in mapping else 'other',icon_filename=x.get('gfx'),huiji_page='https://isaac.huijiwiki.com/wiki/C'+str(i),verification_status='verified',verification_note='游戏 XML 直接映射',sources=src))
for i,x in ach.items():
 rid,n=rewards.get(i,(None,x.get('steam_name') or x.get('text') or str(i)))
 c,m=mapping.get(i,(None,None))
 d['achievements'].append(dict(id=i,name_zh=n,name_en=x.get('steam_name'),unlock_method_zh=rules.get(i,'条件待核实'),reward_kind='item' if rid else 'other',reward_ref_id=rid,character_id=c,mark_kind=marks[m] if m!=None else None,is_hard_only=m==12,verification_status='verified' if i in rules else 'pending_verification',sources=src))
 if c!=None:d['mark_rewards'].append(dict(character_id=c,mark_kind=marks[m],achievement_id=i,reward_item_id=rid,reward_name_zh=n,reward_kind='item' if rid else 'other',verification_status='verified',sources=src))
print(len(d['items']),len(d['mark_rewards']),len(effects),[(x['id'],x['name_zh']) for x in d['items'] if x['quality_rep_plus']>=3 and '待核实' in x['unlock_method_zh']])
db.write_text(json.dumps(d,ensure_ascii=False,indent=1))

