// The lock of threads.iasm, on Linux.   gcc -O2 -pthread futex.c -o futex && ./futex 4
#define _GNU_SOURCE
#include <linux/futex.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static _Atomic uint32_t word;           // 0 free, 1 taken, 2 others may be waiting
static _Atomic long waits, wakes;       // how often the kernel was needed
static long counter;                    // what the lock protects
enum { ROUNDS = 1000000 };

static void lock_take(_Atomic uint32_t *w) {
    uint32_t old = 0;
    if (atomic_compare_exchange_strong(w, &old, 1)) return;             // nobody had it
    while (atomic_exchange(w, 2) != 0) {                                // say that we wait
        atomic_fetch_add_explicit(&waits, 1, memory_order_relaxed);
        syscall(SYS_futex, w, FUTEX_WAIT_PRIVATE, 2, NULL, NULL, 0);    // sleep while it is 2
    }
}
static void lock_free(_Atomic uint32_t *w) {
    if (atomic_exchange(w, 0) == 2) {
        atomic_fetch_add_explicit(&wakes, 1, memory_order_relaxed);
        syscall(SYS_futex, w, FUTEX_WAKE_PRIVATE, 1, NULL, NULL, 0);    // one is enough
    }
}
static void *work(void *unused) {
    for (int i = 0; i < ROUNDS; i++) { lock_take(&word); counter++; lock_free(&word); }
    return unused;
}
int main(int argc, char **argv) {
    int n = argc > 1 ? atoi(argv[1]) : 4;
    pthread_t t[64];
    if (n < 1 || n > 64) return 2;
    struct timespec a, b;
    clock_gettime(CLOCK_MONOTONIC, &a);
    for (int i = 0; i < n; i++) if (pthread_create(&t[i], NULL, work, NULL)) return 1;
    for (int i = 0; i < n; i++) pthread_join(t[i], NULL);
    clock_gettime(CLOCK_MONOTONIC, &b);
    double ns = (b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec);
    printf("%2d threads: counted %ld of %ld, %.1f ns each, %ld waits, %ld wakes\n",
           n, counter, (long)n * ROUNDS, ns / n / ROUNDS, waits, wakes);
    return counter != (long)n * ROUNDS;
}
