# Writes world/missions/minister_chos_estate.json
import json,sys
T,Y="Master Togo","Yijo Tahn"
def walk(who,*way): return {"walk":{"who":who,"way":[list(p) for p in way]}}
def there(who,at,within=150): return {"there":{"who":who,"at":list(at),"within":within}}
def near(at,within=1250): return {"near":{"at":list(at),"within":within}}
def clear(at,within=1400): return {"clear":{"at":list(at),"within":within}}
def dead(who): return {"dead":who}
def after(step): return {"step":step}
steps=[]
def step(name,needs,later,*does):
    it={"name":name}
    if needs: it["needs"]=needs
    if later: it["later"]=later
    it["does"]=list(does); steps.append(it)
G1="the guards behind the second door"; G2="the guards in the garden"; G3="the guards at the crossing"; G4="the guards with Tahnjo"
G5="the guards behind the bridge"; L1="the guards whom Togo lures"; L2="the guards on patrol"; L3="the guards on the square"; P1="the first pair on patrol"; P2="the second pair on patrol"
FIND="Find Minister Cho"; LT="Master Togo must survive to reach the Minister's Estate"; LY="Yijo Tahn must survive to reach the Minister's Estate"; LAST="Defeat the afflicted minister"
step("begins",[],0,{"add_goal":FIND},{"add_goal":LT},{"add_goal":LY})
step("Yijo sets out",[{"passed":12.8}],0,walk(Y,(5977,-7677)))
step("Togo sets out",[{"passed":13.8}],0,walk(T,(6139,-7246),(5553,-7650)))
step("the first door opens",[after("Togo sets out"),there(T,(5553,-7650))],10.8,{"open":9},
     walk(T,(3568,-9301),(2621,-9593),(1400,-9693)))
step("Yijo goes through the first door",[after("the first door opens")],5.4,walk(Y,(5379,-7909),(3621,-9490),(2544,-9676),(1463,-9560)))
step("the second door opens",[after("the first door opens"),there(T,(1400,-9693))],29,{"open":13},walk(T,(432,-8772)))
step("Yijo goes through the second door",[after("the second door opens")],6.3,walk(Y,(1341,-9484),(467,-8829),(364,-8707)))
step("Togo goes into the garden",[after("the second door opens"),dead(G1),there(T,(432,-8772))],12.3,
     walk(T,(413,-8746),(192,-8097),(192,-7890)))
step("Yijo goes into the garden",[after("Yijo goes through the second door"),dead(G1),there(Y,(364,-8707))],3.5,walk(Y,(-174,-8069),(142,-7831),(206,-7784)))
step("the third door opens",[after("the second door opens"),dead(G1),dead(G2)],10.4,{"open":24})
step("Togo goes to the third door",[after("Togo goes into the garden"),dead(G2),there(T,(192,-7890))],3.7,
     walk(T,(392,-7672),(1308,-7060),(1523,-6182),(1667,-6013),(2992,-5221)),
     walk(Y,(799,-7419),(1731,-6936),(1737,-6401),(2389,-5538),(2926,-5063)))
step("Togo goes to the tree",[after("Togo goes to the third door"),there(T,(2992,-5221)),near((4579,-5539),700)],17,
     walk(T,(3791,-6158),(4579,-5539)),walk(Y,(3595,-5825),(4016,-5931),(4636,-5611)))
step("the fourth door opens",[after("Togo goes to the tree"),there(T,(4579,-5539))],31.6,{"open":18},
     walk(T,(4577,-4969),(4171,-4146)),walk(Y,(4384,-4323),(4320,-4109)))
step("Togo goes to the crossing",[after("the fourth door opens"),there(T,(4171,-4146))],2,walk(T,(4403,-2656)),walk(Y,(4367,-4264),(4307,-2802)))
step("Togo goes on from the crossing",[after("Togo goes to the crossing"),dead(G3),there(T,(4403,-2656))],5.2,walk(T,(4995,-2284)),walk(Y,(4331,-2790),(4648,-2634)))
step("Togo goes to the bridge",[after("Togo goes on from the crossing"),dead(G4),there(T,(4995,-2284))],1,walk(T,(5986,-1661)),walk(Y,(4670,-2623),(6136,-1899)))
step("Togo goes onto the bridge",[after("Togo goes to the bridge"),there(T,(5986,-1661))],1.9,walk(T,(5955,-1600),(5429,-655),(5206,-403),(4821,-213)))
step("Yijo goes onto the bridge",[after("Togo goes onto the bridge")],6.2,walk(Y,(5452,-878),(5082,-485)))
step("Togo leaves the bridge",[after("Togo goes onto the bridge"),dead(G5),there(T,(4821,-213))],2.8,
     walk(T,(2963,664),(2658,1195)))
step("Yijo leaves the bridge",[after("Yijo goes onto the bridge"),after("Togo leaves the bridge"),there(Y,(5082,-485))],0,walk(Y,(3009,630),(2609,1045)))
step("the fifth door opens",[after("Togo leaves the bridge"),there(T,(2658,1195))],22.5,{"open":32},
     {"walk":{"who":L2,"speed":380,"way":[[-340,732],[-789,-388],[-1651,-1487],[-1650,-2100],[-1487,-2668],[-1615,-1886],[-1115,-994],[-739,-576],[-355,650],[-64,1048]]}})
step("Togo lures the guards",[after("the fifth door opens")],3.3,walk(T,(1280,1800),(816,1315)))
step("the guards come",[after("Togo lures the guards"),there(T,(816,1315),250)],0,{"wake":L1})
step("Togo runs back",[after("the guards come")],1.5,{"run":{"who":T,"way":[[1232,1834],[2421,1298],[2575,1232]]}})
step("Togo goes to the square",[after("Togo runs back"),dead(L1),there(T,(2575,1232))],0.5,
     walk(T,(1462,1658),(225,969)),walk(Y,(1865,1593),(1432,1652),(-282,881),(-313,770)))
step("the patrol comes",[after("Togo goes to the square"),there(T,(225,969),1000)],0,{"wake":L2})
step("Togo crosses the square",[after("the patrol comes"),dead(L2),there(T,(225,969))],2.3,walk(T,(-171,452)),walk(Y,(-458,149)))
step("Togo leaves the square",[after("Togo crosses the square"),dead(L3),there(T,(-171,452))],1.9,walk(T,(-474,-559)),walk(Y,(-592,-359),(-1309,-1056)))
step("Togo goes to the last guards",[after("Togo leaves the square"),there(T,(-474,-559)),near((-474,-559))],2.3,
     walk(T,(-1669,-1635),(-1343,-3123),(-2264,-4348)),walk(Y,(-1753,-1512),(-1624,-2127),(-1235,-2900),(-2572,-4436)))
step("Togo goes to the sixth door",[after("Togo goes to the last guards"),there(T,(-2264,-4348)),clear((-2264,-4348)),near((-2264,-4348))],1.8,
     walk(T,(-3292,-4610)),walk(Y,(-3173,-4711)))
step("the sixth door opens",[after("Togo goes to the sixth door"),there(T,(-3292,-4610))],24.7,{"open":62})
step("Togo goes through the sixth door",[after("the sixth door opens")],7.7,walk(T,(-3514,-4886)),walk(Y,(-3526,-5010)))
stops=[
 # name, place, leaves after, way of Togo there, place and way of Yijo
 ("Togo goes on after the Afflicted Horror",(-3514,-4886),1.1,[(-4150,-5697),(-5271,-6804),(-6240,-7204)],[(-5224,-6900),(-6009,-7157),(-7243,-7352),(-7498,-7129)]),
 ("Togo goes into the menagerie",(-6240,-7204),3.8,[(-7316,-7219),(-7761,-6882),(-8503,-5380)],[(-7828,-6791),(-8244,-5727)]),
 ("Togo goes to the first animals",(-8503,-5380),1,[(-8561,-5340),(-8997,-5295),(-9140,-5066),(-9038,-4501)],[(-9107,-4892),(-9109,-4214)]),
 ("Togo goes through the menagerie",(-9038,-4501),2.5,[(-9049,-4384),(-9349,-3028),(-8737,-2448)],[(-9190,-3960),(-9579,-2717),(-8832,-2212)]),
 ("Togo goes to the last animals",(-8737,-2448),2.4,[(-8551,-2281)],[(-8685,-2118),(-8307,-1874)]),
 ("Togo leaves the menagerie",(-8551,-2281),3.6,[(-8086,-1883),(-7597,-1004),(-6912,1186)],[(-7824,-1359),(-7020,29),(-7013,1190)]),
 ("Togo goes to the estate",(-6912,1186),1.4,[(-7171,1814),(-8111,2230)],[(-7200,1837),(-8240,2402)]),
 ("Togo goes past the pond",(-8111,2230),3.2,[(-9970,1530)],[(-8747,2143),(-10019,1465),(-10292,1500)]),
 ("Togo goes through the estate",(-9970,1530),1.7,[(-10443,1399),(-11222,2148),(-12139,1441)],[(-10415,1562),(-11111,2171),(-11443,2074),(-11953,1586),(-12506,1370)]),
 ("Togo goes to the minister",(-12139,1441),1.8,[(-14254,1220),(-14388,1378),(-14528,2355),(-16751,2449)],[(-13014,1247),(-14457,1233),(-14495,2321),(-16703,2406)]),
]
before="Togo goes through the sixth door"
for name,at,later,t,y in stops:
    needs=[after(before)]
    if name.endswith("Afflicted Horror"): needs.append(dead("Afflicted Horror"))
    step(name,needs+[there(T,at),clear(at),near(at)],later,walk(T,*t),walk(Y,*y)); before=name
SICK=["Sickened Guard","Sickened Servant","Sickened Scribe","Sickened Lynx","Sickened Moa","Sickened Stalker","Sickened Wolf","Sickened Warthog","Sickened Bear",G1,G2,G3,G4,G5,L1,L2,L3,P1,P2,"Afflicted Horror"]
step("the minister turns",[{"talked_to":"Minister Cho"}],0,{"reach_goal":FIND},{"reach_goal":LT},{"reach_goal":LY},{"add_goal":LAST},
     {"go_along":T},{"go_along":Y},*[{"leave":it} for it in SICK],{"leave":"Minister Cho"},{"kill":"the minister's own guards"},
     {"bring":[-16618,2456]},{"come":"the minister"},{"cinematic":4})
step("the minister is dead",[dead("Diseased Minister")],0,{"reach_goal":LAST},"win",{"cinematic":4})
WIKI="https://wiki.guildwars.com/wiki/Minister_Cho's_Estate"
d={"map":214,"name":"Minister Cho's Estate","sources":[
 WIKI+": the goals, that Togo and Yijo have to live, that a door opens after each lesson, that somebody has to go to the tree, that Togo lures guards who attack nobody before he is close, that the two go on once the party is with them, that the minister is another one when spoken to, and the times for the rewards",
 "The pages of Master Togo and Yijo Tahn: their skills",
 "Recording of 2026-12-31, 14:16, in hard mode, from the beginning to the end: where the foes stand, the way of Togo and Yijo and how long they stay at each of their stops, when each door opens, that two pairs of guards patrol around the ruin before the sixth door in opposite directions, that all foes who are left are gone when the player talks to the minister, where everybody is then, and that Togo and Yijo have 720 health. What healed them by a known amount shows it. The wiki has nothing about these",
 "Not here: the Lost Boy, who runs from the tree to the estate. He neither fights nor opens anything",
 "Guesses, because neither tells it: what a door waits for, besides that Togo stands there and the foes before it are dead, and how close the party has to be for Togo to go on: 1,250, which is what it was at most",
],
"start":[6588,-8028],"leads_to":251,"master_below":1200,"expert_below":1500,"bot":"bots/missions/factions/minister_chos_estate.json",
"allies":[{"name":T,"waits":True,"speed":250,"health_in_hard_mode":720},{"name":Y,"waits":True,"speed":250,"health_in_hard_mode":720},
  {"name":"the minister's own guards","model":3130},{"name":"the minister's own guards","model":3131}],
"foes":[
 {"name":G1,"model":3825,"at":[-480,-7950]},{"name":G2,"model":3825,"at":[1550,-6500]},
 {"name":G3,"model":3825,"at":[5434,-2146]},{"name":G4,"model":3825,"at":[6561,-1514]},{"name":G5,"model":3825,"at":[1899,1523]},
 {"name":L1,"model":3825,"at":[224,1069],"within":30,"stands":True,"heeds_nobody":True},
 {"name":L1,"model":3825,"at":[0,898],"within":30,"stands":True,"heeds_nobody":True},
 {"name":L2,"model":3825,"at":[-80,1100],"within":160,"stands":True,"heeds_nobody":True},
 {"name":L3,"model":3825,"at":[-475,-672]},
 {"name":P1,"model":3825,"at":[-1386,-3139],"within":30,"patrol":[[-1300,-2950],[-2800,-1850],[-3750,-3560]]},
 {"name":P1,"model":3825,"at":[-1303,-2727],"within":30},
 {"name":P2,"model":3825,"at":[-1490,-2770],"within":60,"patrol":[[-1300,-2950],[-3750,-3560],[-2800,-1850]]}],
"people":[{"name":"Minister Cho","model":3292,"at":[-17031,2448]}],
"teams":[{"name":"the minister","recorded":["Diseased Minister"]}],
"steps":steps}
# Written as the others are: one step in a few lines
def one(x): return json.dumps(x,ensure_ascii=False)
def step_text(s):
    whole=one(s)
    if len(whole)<=150: return "\t\t"+whole
    head={k:v for k,v in s.items() if k!="does" and k!="needs"}
    out="\t\t"+one(head)[:-1]
    if "needs" in s:
        n=one(s["needs"])
        if len(n)<=120: out+=', "needs": '+n
        else: out+=', "needs": [\n'+",\n".join("\t\t\t"+one(x) for x in s["needs"])+"\n\t\t]"
    return out+', "does": [\n'+",\n".join("\t\t\t"+one(x) for x in s["does"])+"\n\t\t]}"
lines=["{"]
items=list(d.items())
for i,(k,v) in enumerate(items):
    end="," if i<len(items)-1 else ""
    if k=="steps": lines.append('\t"steps": [\n'+",\n".join(step_text(s) for s in v)+"\n\t]"+end)
    elif k in("sources","allies","foes","people","teams"): lines.append('\t%s: [\n'%one(k)+",\n".join("\t\t"+one(x) for x in v)+"\n\t]"+end)
    else: lines.append("\t%s: %s%s"%(one(k),one(v),end))
lines.append("}")
text="\n".join(lines)+"\n"
assert json.loads(text)==d
open(sys.argv[1],"w",encoding="utf8",newline="\n").write(text)
