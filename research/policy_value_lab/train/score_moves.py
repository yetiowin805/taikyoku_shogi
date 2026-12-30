"""Score positions with several nnj workers; skip any position over LIMIT seconds. score_moves.py DEPTH IN OUT LIMIT PROCS (keeps what OUT already has)"""

import json
import os
import queue
import select
import subprocess
import sys
import threading

d, fi, fo, lim, np = sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4]), int(sys.argv[5])
cmd = ["bin/nnj", "agent.json", d, "400", "30"]


def key(r):
    return (r["slot"], r["i"])


done = {key(json.loads(line)) for line in open(fo) if line.endswith("\n")} if os.path.exists(fo) else set()
q = queue.Queue()
[q.put(line) for line in open(fi) if key(json.loads(line)) not in done]
lock = threading.Lock()
out = open(fo, "a")
skip = []


def work():
    p = None
    while True:
        try:
            line = q.get_nowait()
        except queue.Empty:
            break
        if p is None:
            p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        p.stdin.write(line.encode())
        p.stdin.flush()
        if select.select([p.stdout], [], [], lim)[0]:
            r = p.stdout.readline().decode()
            if r.endswith("\n"):
                with lock:
                    out.write(r)
                    out.flush()
                continue
        p.kill()
        p.wait()
        p = None
        with lock:
            skip.append(json.loads(line)["slot"])
    if p:
        p.stdin.close()
        p.wait()


T = [threading.Thread(target=work) for _ in range(np)]
[t.start() for t in T]
[t.join() for t in T]
print(fo, "scored", sum(1 for _ in open(fo)), "skipped over", lim, "s:", len(skip))
