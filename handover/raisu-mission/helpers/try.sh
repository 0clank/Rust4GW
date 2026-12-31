cd /c/Users/PC/AppData/Local/Temp/claude/s/758643839225/scratchpad/rgw
n=$1; shift
for v in "$@"; do bash ../an/sim.sh --runs $n --bot ../run$v.json > ../sim$v.txt 2>&1; echo "$v $(python -X utf8 ../an/sum.py ../sim$v.txt | tr '\n' ' ' | cut -c1-${W:-420})"; done
