# Infrastructure

## Setting Up a Fresh Deployment

Create a new VM using the hetzner cloud console:
  - use any OS image
  - place the contents of [./config/cloud-init.yaml] in the "cloud init" input
  
Put the host into your SSH config and name it `c3place`.
  
Boot into **rescue mode** using web interface, making sure to select your SSH pubkey.

Run the script to download the latest arch qemu image and flash it on the VM's disk:
```sh
scp deploy/remote/install-arch.sh root@c3place:/root/
ssh root@c3place ./install-arch.sh
```

This will also reboot the server and run cloud-init afterwards.

Remove the host from your `.ssh/known_hosts` because it will have a new fingerprint after the arch installation.

After the reboot, run the bootstrap script once to install postgres, a firewall, backend systemd service etc.:
```sh
deploy/bootstrap.sh
```

The bootstrap script installs configuration files using `sync-config.sh`, which can also be rerun to reinstall configuration files from the local repo without restarting any services:
```sh
deploy/sync-config.sh
```

Afterwards, you can run the deployment script anytime to deploy the version currently checked out on your local machine:

```sh
deploy/deploy.sh
```
