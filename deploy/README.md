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

You'll probably have to remove the host from your `.ssh/known_hosts` because it will have a new fingerprint after the arch installation.

After the reboot, run the script that configures postgres, a firewall, backend systemd service etc.:
```sh
scp -r deploy arch@<ip>:
ssh -t arch@<ip> sudo /home/arch/deploy/configure-arch.sh
```

Afterwards, you can run the deployment script anytime to deploy the version currently checked out on your local machine:

```sh
deploy/deploy.sh <host>
```
