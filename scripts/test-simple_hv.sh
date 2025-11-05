#!/bin/bash

export PATH="/opt/musl/riscv64-linux-musl-cross/bin:$HOME/.cargo/bin:$PATH"

tmp_file=hv_output.txt
grep_content="Shutdown vm normally!"

cd arceos/ || exit


rm pflash.img
rm disk.img

make pflash_img
make disk_img

make payload
echo 'zxcvbnm.1' | sudo -S ./update_disk.sh payload/skernel2/skernel2

make run A=exercises/simple_hv/ BLK=y | tee $tmp_file

output=$(grep -a "$grep_content" $tmp_file | tail -n1  )

rm -rf $tmp_file 

if [[ -z "$output" ]]; then
    echo "simple_hv default"
    exit 1
else 
    echo "simple_hv pass"
    exit 0
fi
