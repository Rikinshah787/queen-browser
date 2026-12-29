# Runs inside the VM: three full passes, raw data in ~/lb/results/1..3
set -eu
export PATH=$HOME/lb/node/bin:$PATH
out=~/lb/results/$(date +%s); mkdir -p "$out"
cd ~/lb/repo
[ ! -e evidence ] || mv evidence "evidence-old-$(date +%s)"
for i in 1 2 3; do
  mkdir evidence; echo "pass $i $(uptime)"
  for m in single load film; do xvfb-run -a node run.mjs $m > evidence/$m.log 2>&1; done
  mkdir "$out/$i"; cp evidence/*.jsonl "$out/$i/"; mv evidence "$out/$i/full"; sleep 10
done
echo "done: $out"
