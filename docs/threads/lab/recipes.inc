; #sem
; sem_down(r1 = word): takes one, and sleeps while there is none. sem_up(r1): gives one back.
sem_down:
    LOAD64 r0, r1, 0
sem_try:
    TEST r0, r0
    JZ sem_none
    ADDI r2, r0, -1
    ATOMIC_CAS r0, r1, r2       ; if it fails, r0 is what the word is now
    JNZ sem_try
    RET
sem_none:
    CLEAR r2
    CALL wait_word              ; while it is 0
    JMP sem_down
sem_up:
    LIT r2, 1
    ATOMIC_ADD r0, r1, r2
    JMP wake_word
; #cond
; cond_wait(r1 = condition, r2 = lock, which the caller has), cond_wake(r1 = condition).
; The condition is a word that only counts up.
cond_wait:
    PUSH r10
    PUSH r11
    PUSH r12
    MOV r10, r1
    MOV r11, r2
    LOAD64 r12, r10, 0          ; before the lock is free
    MOV r1, r11
    CALL lock_free
    MOV r1, r10
    MOV r2, r12
    CALL wait_word              ; returns at once if somebody has counted since
    MOV r1, r11
    CALL lock_take
    POP r12
    POP r11
    POP r10
    RET
cond_wake:
    LIT r2, 1
    ATOMIC_ADD r0, r1, r2
    JMP wake_word
; #barrier
; barrier(r1 = two words: arrived, round; r2 = how many must come)
barrier:
    PUSH r10
    PUSH r11
    MOV r10, r1
    LOAD64 r11, r10, 8          ; this round
    LIT r3, 1
    ATOMIC_ADD r0, r10, r3
    INC r0
    CMP r0, r2
    JNZ barrier_wait
    CLEAR r0                    ; the last one opens it
    STORE64 r10, 0, r0
    ADDI r1, r10, 8
    LIT r3, 1
    ATOMIC_ADD r0, r1, r3
    CALL wake_word
    JMP barrier_open
barrier_wait:
    ADDI r1, r10, 8
    MOV r2, r11
    CALL wait_word
    LOAD64 r0, r10, 8
    CMP r0, r11
    JZ barrier_wait             ; a signal, not the last one
barrier_open:
    POP r11
    POP r10
    RET
; #once
; once(r1 = word, r2 = function): the first one calls it, and the others wait until it is done.
once:
    CLEAR r0
    LIT r3, 1
    ATOMIC_CAS r0, r1, r3
    JNZ once_wait
    PUSH r1
    CALLR r2
    POP r1
    LIT r2, 2
    ATOMIC_XCHG r0, r1, r2
    JMP wake_word
once_wait:
    LOAD64 r0, r1, 0
    CMPI r0, 2
    JZ once_done
    LIT r2, 1
    CALL wait_word
    JMP once_wait
once_done:
    RET
