"""Explores every interleaving of the lock in threads.iasm, and of changed versions of it.

One step is one atomic thing: an instruction that touches the word, or a whole system call
(the kernel is never interrupted). Threads each take and free the lock ROUNDS times."""
import sys
from collections import deque

# pc names: cas, xchg, wait, crit, free, wake, done; a thread is (pc, rounds left, asleep)
def explore(threads, rounds, wake="all", after="2", compare=True, recheck=True, free="xchg"):
    start = (0, tuple(("cas", rounds, 0) for _ in range(threads)))
    came = {start: None}
    queue = deque([start])
    def result(kind, state):
        path = []
        while came[state]:
            state, text = came[state]
            path.append(text)
        return kind, len(came), path[::-1]
    while queue:
        state = queue.popleft()
        word, ts = state
        inside = sum(t[0] in ("crit",) for t in ts)
        if inside > 1:
            return result("TWO OWNERS", state)
        moves = []
        for i, (pc, left, asleep) in enumerate(ts):
            if asleep or pc == "done":
                continue
            def go(w, new, text, others=None):
                all_ = list(others or ts)
                all_[i] = new
                moves.append(((w, tuple(all_)), f"T{i+1} {text}"))
            if pc == "cas":
                if word == 0: go(1, ("crit", left, 0), "CAS 0->1: has the lock")
                else: go(word, ("xchg", left, 0), f"CAS fails, word is {word}")
            elif pc == "xchg":
                if word == 0: go(2, ("crit", left, 0), "XCHG 2, was 0: has the lock")
                else: go(2, ("wait", left, 0), f"XCHG 2, was {word}")
            elif pc == "retry1":     # takes the lock as 1 after sleeping
                if word == 0: go(1, ("crit", left, 0), "CAS 0->1 after sleeping: has the lock")
                else: go(word, ("xchg", left, 0), f"CAS fails, word is {word}")
            elif pc == "wait":
                back = "xchg" if after == "2" else "retry1"
                if compare and word != 2: go(word, (back, left, 0), f"wait_word: word is {word}, returns")
                else: go(word, ("wait" if recheck else back, left, 1), "wait_word: sleeps")
            elif pc == "crit":
                if free == "xchg":
                    go(0, ("wake" if word == 2 else ("cas" if left > 1 else "done"), left - (word != 2), 0),
                       f"frees, word was {word}")
            elif pc == "wake":
                others = list(ts)
                sleepers = [k for k, t in enumerate(ts) if t[2]]
                nxt = ("cas" if left > 1 else "done", left - 1, 0)
                if wake == "all" or not sleepers:
                    for k in sleepers: others[k] = (ts[k][0], ts[k][1], 0)
                    go(word, nxt, f"wake_word: wakes {len(sleepers)}", others)
                else:
                    for k in sleepers:
                        o = list(ts); o[k] = (ts[k][0], ts[k][1], 0)
                        go(word, nxt, f"wake: wakes T{k+1}", o)
        if not moves and any(t[0] != "done" for t in ts):
            return result("SLEEPS FOREVER", state)
        for new, text in moves:
            if new not in came:
                came[new] = (state, text)
                queue.append(new)
    return "ok", len(came), []

if __name__ == "__main__":
    cases = [
        ("threads.iasm as it is", {}),
        ("wakes one, not all", dict(wake="one", recheck=False)),
        ("wakes one, sleeper rechecks in the kernel", dict(wake="one")),
        ("wakes all, takes as 1 after sleeping", dict(after="1")),
        ("wakes one, takes as 1 after sleeping", dict(wake="one", after="1", recheck=False)),
        ("sleeps without comparing", dict(compare=False, recheck=False)),
    ]
    for n, r in ((2, 3), (3, 3), (4, 3)):
        for name, options in cases:
            kind, states, path = explore(n, r, **options)
            print(f"{n} threads x {r}: {name}: {kind}, {states} states")
            if path and n == 3 or path and n == 2:
                for p in path: print("     ", p)
