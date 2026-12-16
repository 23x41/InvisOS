; What the network modules of the kernel share. Include kernel.inc first. Addresses and ports
; are numbers in registers and in sockets; in frames they are stored the other way round,
; as everything on a network.

; A frame: an Ethernet header, an IP header without options, and the body
.equ FRAME_TO, 0
.equ FRAME_FROM, 6
.equ FRAME_TYPE, 12
.equ TYPE_IP, 0x0008                   ; as LOAD16 sees them
.equ TYPE_ARP, 0x0608
.equ IP_HEADER, 14
.equ IP_LENGTH, 16
.equ IP_NUMBER, 18
.equ IP_FRAGMENT, 20
.equ IP_HOPS, 22
.equ IP_PROTOCOL, 23
.equ IP_CHECKSUM, 24
.equ IP_SOURCE, 26
.equ IP_TARGET, 30
.equ BODY, 34
.equ BODY_MOST, 1480
.equ IP_HEADER_SIZE, 20
.equ PROTOCOL_ICMP, 1
.equ PROTOCOL_TCP, 6
.equ PROTOCOL_UDP, 17

; The header of TCP, counted from the start of the frame
.equ T_FROM, 34
.equ T_TO, 36
.equ T_NUMBER, 38
.equ T_ACKNOWLEDGED, 42
.equ T_SIZE, 46                        ; its size, in the upper 4 bits
.equ T_FLAGS, 47
.equ T_WINDOW, 48
.equ T_URGENT, 52
.equ T_DATA, 54                        ; after a header without options
.equ FIN, 1
.equ SYN, 2
.equ RST, 4
.equ PSH, 8
.equ ACK, 16

; A packet in kernel memory: a frame or a message that waits
.equ P_NEXT, 0
.equ P_LENGTH, 8                       ; of the data
.equ P_ADDRESS, 16                     ; who sent it, in a socket's queue
.equ P_PORT, 24
.equ P_DATA, 32
.equ PACKET_SIZE, 1552

; A socket
.equ S_NEXT, 0                         ; all sockets are in a list
.equ S_TYPE, 8
.equ S_STATE, 16
.equ S_LOCAL, 24                       ; address, or 0 for any
.equ S_LOCAL_PORT, 32
.equ S_REMOTE, 40
.equ S_REMOTE_PORT, 48
.equ S_ERROR, 56                       ; for the next call to report, positive
.equ S_FLAGS, 64
.equ S_TIMEOUT, 72                     ; how long receiving may take, or 0
.equ S_UNTIL, 80                       ; when the one that waits now gives up, or 0
.equ S_QUEUE, 88                       ; datagrams that wait
.equ S_QUEUE_LAST, 96
.equ S_QUEUED, 104
; For a stream
.equ S_IN, 112                         ; rings of RING_SIZE bytes: what came in,
.equ S_IN_START, 120
.equ S_IN_COUNT, 128
.equ S_OUT, 136                        ; and what is not acknowledged yet or not sent
.equ S_OUT_START, 144
.equ S_OUT_COUNT, 152
.equ S_ACKED, 160                      ; the number of the first byte in S_OUT
.equ S_SENT, 168                       ; the next to send
.equ S_SENT_MOST, 176                  ; after the last that was ever sent
.equ S_WINDOW, 184                     ; what the other side has room for
.equ S_EXPECTED, 192                   ; the next number from the other side
.equ S_OFFERED, 200                    ; the window that it knows of
.equ S_SEGMENT, 208                    ; the most data in a segment
.equ S_TIMER, 216                      ; when to send again, or 0
.equ S_PATIENCE, 224                   ; how long that takes now
.equ S_TRIES, 232
.equ S_FLIGHT, 240                     ; congestion: how much may be under way
.equ S_THRESHOLD, 248
.equ S_REPEATS, 256                    ; acknowledgements of the same byte
.equ S_TIMED, 264                      ; measures how long an answer takes: from when, or 0
.equ S_TIMED_BYTE, 272
.equ S_TRIP, 280                       ; smoothed, and how much it varies
.equ S_VARIES, 288
.equ S_LISTENER, 296                   ; the socket that accepts it, or 0
.equ S_BACKLOG, 304
.equ SOCKET_SIZE, 312

; S_STATE
.equ STATE_NEW, 0                      ; also for a connection that is over
.equ STATE_LISTEN, 1
.equ STATE_CALLING, 2                  ; SYN sent
.equ STATE_ANSWERING, 3                ; SYN received and answered
.equ STATE_OPEN, 4
.equ STATE_LINGER, 5                   ; closed on both sides; late segments may come

; S_FLAGS
.equ FLAG_ORPHAN, 1                    ; no program has it any more
.equ FLAG_OUT_CLOSED, 2                ; a FIN follows what is in S_OUT
.equ FLAG_OUT_DONE, 4                  ; and the other side has it
.equ FLAG_IN_CLOSED, 8                 ; the other side's FIN came
.equ FLAG_IN_REFUSED, 16               ; shutdown: the program doesn't read any more
.equ FLAG_ANSWER, 32                   ; an acknowledgement must go out
.equ FLAG_PROBE, 64                    ; send a byte even into a closed window
.equ FLAG_CONNECTING, 128              ; connect hasn't returned yet
.equ FLAG_FIRST_CLOSED, 256            ; the other side closed before we had

.equ RING_SIZE, 8192
.equ RING_MASK, 8191
.equ RING_ORDER, 1
.equ SOCKETS_MOST, 64
.equ QUEUED_MOST, 8                    ; datagrams that wait in a socket
.equ PACKETS_MOST, 64                  ; packets in kernel memory
