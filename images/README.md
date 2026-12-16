# images

`invisos.img` is the disk that `make run` boots from, made the first time. Your files in
InvisOS are on it; delete it to start afresh. `invisos.img.programs` says which programs were
installed. `make virtualbox` uses the same disk: `invisos.img.vmdk` describes it to VirtualBox, `invisos.img.boot` is the disk with
the VM and the kernel, and `invisos.img.machine` has the machine's name. Git ignores everything here except this file.
