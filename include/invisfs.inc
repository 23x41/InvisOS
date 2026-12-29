; InvisFS on the disk, for the kernel, mkfs and fsck. docs/ISA.md describes it, and
; scripts/check_disk.py has its own copy of these numbers. Every field is 8 bytes.

.equ BLOCK_SIZE, 4096
.equ BLOCK_SHIFT, 12
.equ BLOCK_OFFSET, 0xfff
.equ BLOCK_BITS, 0x8000                ; bits in a block of the bitmap

; Block 0, the superblock
.equ SB_MAGIC, 0
.equ SB_BLOCKS, 8                      ; blocks in the file system
.equ SB_INODES, 16
.equ SB_BITMAP, 24                     ; first block of the bitmap: a bit per block
.equ SB_TABLE, 32                      ; first block of the inode table
.equ SB_DATA, 40                       ; first block for files
.equ FS_MAGIC, 0x3153_4673_6976_6e49   ; "InvisFS1"
; While enlarge puts a larger bitmap and inode table in their place, block 0 has this instead,
; then the first block of the copy that they come from, and how many blocks that has
.equ FS_MOVING, 0x6d53_4673_6976_6e49  ; "InvisFSm"

; An inode. Inode N is entry N - 1 of the table; MODE 0 means it is free.
.equ D_MODE, 0
.equ D_LINKS, 8                        ; names it has, and for a directory its subdirectories
.equ D_OWNER, 16                       ; user id, then group id, 32 bits each
.equ D_SIZE, 24
.equ D_TIME, 32                        ; of the last change to its contents: seconds since 1970
.equ D_OVERFLOW, 40                    ; a block with more extents, or 0
.equ D_EXTENTS, 48                     ; a device's number is where the first one starts
.equ INODE_SIZE, 128
.equ INODES_PER_BLOCK, 32
.equ ROOT_INODE, 1

; An extent is a run of blocks: the first one, and how many. A count of 0 ends the
; list. Blocks past the end of the file are allowed; their contents mean nothing.
.equ EXTENT_SIZE, 16
.equ INODE_EXTENTS, 5
.equ BLOCK_EXTENTS, 255                ; in an overflow block
.equ NEXT_OVERFLOW, 4080               ; and then the next overflow block, or 0

; A directory entry. The entries of a block fill it; inode 0 means an unused one.
; getdents gives programs entries in the same form.
.equ ENTRY_INODE, 0
.equ ENTRY_LENGTH, 8                   ; 32 bits: from this entry to the next one
.equ ENTRY_NAME_LENGTH, 12             ; 32 bits
.equ ENTRY_NAME, 16                    ; and a 0
.equ ENTRY_LEAST, 24
.equ NAME_MAX, 255
