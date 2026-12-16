; What accounts.iasm and records.iasm leave in memory for programs.

; The account that account_find found
.equ ACCOUNT_USER, 0x701_0000           ; numbers
.equ ACCOUNT_GROUP, 0x701_0008
.equ ACCOUNT_NAME, 0x701_0100           ; strings, TEXT_ROOM bytes each
.equ ACCOUNT_HOME, 0x701_0200
.equ ACCOUNT_SHELL, 0x701_0300
.equ TEXT_ROOM, 256

.equ FIELDS, 0x701_0400                 ; MAX_FIELDS pointers: the line record_find found
.equ MAX_FIELDS, 8
.equ GROUPS, 0x701_0500                 ; the numbers account_groups found
.equ MAX_GROUPS, 8
.equ FIRST_USER, 1000                   ; the number of the first user besides root
.equ NAME_MOST, 31                      ; bytes in a user's name
.equ PASSWORD_ROOM, 128
