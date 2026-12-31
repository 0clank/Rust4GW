import sqlite3,sys
c=sqlite3.connect(sys.argv[1]+'/world/world.db')
# claws with a rank: enough critical hits to count as a fighter, only for the kinds whose claws were too weak
for s in (617,628,625,627):
    print(s,c.execute("select value,count from seen_value where stats=? and measure='attacks'",(s,)).fetchall())
    c.execute("insert into seen_value values(?,'attacks','critical',40) on conflict do update set count=40",(s,))
c.execute("insert into seen_skill values(629,1754,10,null)")
src='trial'
for x,y in ((6500,-2750),(2500,2500),(-8500,15000)):
    c.execute("insert into ground_effect_place(map,game_skill,x,y,low,high,is_guess,source) values(499,493,?,?,-506,-489,1,?)",(x,y,src))
c.commit(); print(c.execute("select count(*) from ground_effect_place where map=499").fetchall())
