# Infrastructure

## Setting Up a Fresh Deployment

Create a new VM using the hetzner cloud console:
  - use any OS image
  - place the contents of [./cloud-init.yaml] in the "cloud init" input
  
Boot into rescue mode using web interface, making sure to select your SSH pubkey.

Run the script to download the latest arch qemu image and flash it on the VM's disk:
```sh
scp deploy/install-arch.sh root@<ip>:/root/
ssh root@<ip> ./install-arch.sh
```

This will also reboot the server and run cloud-init afterwards.
