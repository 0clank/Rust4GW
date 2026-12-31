# puts back what reading again leaves out, and adds what is written by hand. usage: after_again.py OLD NEW
import sqlite3,sys
old=sqlite3.connect(f'file:{sys.argv[1]}?mode=ro',uri=True); new=sqlite3.connect(sys.argv[2])
new.execute('pragma foreign_keys=on')
have={r[0] for r in new.execute('select recording from seen_run')}
lost=[r for r in old.execute('select * from seen_run') if r[0] not in have]
for r in lost:
    new.execute(f"insert into seen_run values ({','.join('?'*len(r))})",r)
    for d in old.execute('select * from seen_run_drop where recording=?',(r[0],)): new.execute(f"insert into seen_run_drop values ({','.join('?'*len(d))})",d)
print(len(lost),'runs put back')
if not new.execute('select 1 from ground_effect_place where map=499 and game_skill=493').fetchone():
    new.execute("insert into ground_effect_place (map,game_skill,high,is_guess,source) values (499,493,25,0,?)",
      ("A recording: 72 of the 88 times that one of the party stood still for 2.5 s below this height it got it, on frozen lakes and on slopes, and none of 368 times above. The other 16 were all around 4300, -3050, at the shore of a lake",))
    print('Icy Ground added')
new.commit(); print(new.execute('pragma foreign_key_check').fetchall(), new.execute('pragma integrity_check').fetchall())
