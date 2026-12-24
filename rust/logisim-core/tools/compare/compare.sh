#!/bin/bash
# Compares logisim-core with the Java version on random circuits.
#
#   compare.sh CLASSPATH OUTDIR KIND FIRST_SEED LAST_SEED
#
# CLASSPATH  the Java version, e.g. the jar made by `./gradlew shadowJar`
# OUTDIR     a new directory for the circuits and both outputs
# KIND       comb (truth tables), seq (clocked circuits), wires (tangled wires)
#            ttl (each TTL chip in turn, some with other chips)
#            or ports (positions of all component ports; FIRST_SEED is ignored)
set -e
[ $# -eq 5 ] || { sed -n '2,12s/^# \?//p' "$0"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
cp=$1; mkdir "$2"; out=$(cd "$2" && pwd); kind=$3; lo=$4; hi=$5
(cd "$here/../.." && cargo build --release --quiet)
rust=$here/../../target/release/logisim-core
case $kind in
  comb) python3 "$here/gensim.py" "$out" c "$lo" "$hi"; format=table,binary ;;
  seq) python3 "$here/gensim.py" "$out" s "$lo" "$hi"; format=table ;;
  wires) python3 "$here/gensoup.py" "$out" w "$lo" "$hi"; format=table,binary ;;
  ttl) python3 "$here/genttl.py" "$out" "$lo" "$hi"; format=table ;;
  ports) python3 "$here/genports.py" "$out" "$hi"; format=ports ;;
  *) echo "unknown kind $kind" >&2; exit 2 ;;
esac
mkdir "$out/classes"
javac -cp "$cp" -d "$out/classes" "$here/Batch.java"
for f in "$out"/*.circ; do printf '%s\t%s\n' "$f" "$format"; done |
  java -Djava.awt.headless=true -cp "$out/classes:$cp" com.cburch.logisim.gui.start.Batch >"$out/java.log" 2>&1
total=0; differ=0; crashed=0
for f in "$out"/*.circ; do
  total=$((total + 1))
  if [ $format = ports ]; then
    "$rust" --dump-ports "$f" >"$f.rust"; java=$f.jports
  else
    code=0; "$rust" --tty $format "$f" >"$f.rust" 2>"$f.err" || code=$?
    echo "exit $code" >>"$f.rust"; java=$f.jout
    if [ "$(tail -n1 "$java")" = "exit 99" ]; then crashed=$((crashed + 1)); echo "Java threw an exception: $f"; continue; fi
  fi
  cmp -s "$java" "$f.rust" || { differ=$((differ + 1)); echo "different: $f"; }
done
echo "$total circuits: $differ different, $crashed with an exception in Java"
[ $differ -eq 0 ]
