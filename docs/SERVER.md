# Parcel as a website

Parcel can run on your own server. Then your mailboxes are open in every browser, at home and on the road.

One server is for one person or one household. There is one password, and whoever knows it sees every mailbox. Separate users do not exist.

Commands and buttons can look a little different on your system or change over time.

## What you need

- A computer that is always on, with [Docker](https://docs.docker.com/engine/install/). It needs 2 GB of memory while Parcel is being built, and very little later.
- A name for it, such as `mail.example.com`, that leads to this computer. You set that up where you bought the domain.
- Ports 80 and 443 open to it. They are needed for HTTPS, without which Parcel does not run on a server.

To look at Parcel on your own computer first, see [Trying it out](#trying-it-out).

## Starting

1. Put Parcel on the server and go into its folder `deploy`:

   ```
   git clone https://github.com/Mailo037/Parcel
   cd Parcel/deploy
   ```

2. Write your name for the server and a new secret key into the file `.env`. Parcel locks the passwords of your mailboxes with this key.

   ```
   echo "PARCEL_DOMAIN=mail.example.com" > .env
   echo "PARCEL_KEY=$(openssl rand -base64 32)" >> .env
   chmod 600 .env
   ```

   Keep a copy of `.env` in a safe place that is not this server, such as your password manager.

3. Start it. The first time takes several minutes, because Parcel is built on your server.

   ```
   docker compose up -d --build
   ```

4. Parcel shows a code for the first visit in its log:

   ```
   docker compose logs parcel
   ```

5. Open `https://mail.example.com`, enter the code and choose a password. The code works once.

Parcel now starts by itself whenever the server starts.

### Trying it out

This needs no name and no HTTPS, and only this computer can open it. Run it in the main folder of Parcel:

```
docker build -f deploy/Dockerfile -t parcel .
docker run --rm -p 127.0.0.1:4600:4600 -e PARCEL_PUBLIC_URL=http://localhost:4600 -v parcel-try:/data parcel
```

Open `http://localhost:4600`. The code stands in the same window. `docker volume rm parcel-try` deletes everything again.

## Logging in

- A browser stays logged in for 30 days after its last visit.
- After three wrong passwords there is a wait that grows with every further one, up to ten minutes. Guesses by strangers do not slow down a browser that was logged in before.
- **Security** in the settings has the form to change the password, and the buttons to log out here or everywhere. Changing the password logs out every other browser.
- **Forgot the password?** This shows a new code. Your mailboxes and your mail stay as they are.

  ```
  docker compose exec parcel parcel-server reset-password
  ```

## Updating

Make a [backup](#backup) first. A newer Parcel can change its database, and an older one cannot read it after that.

```
git pull
docker compose pull caddy
docker compose build --pull
docker compose up -d
```

[CHANGELOG.md](../CHANGELOG.md) says what is new.

## Backup

Your mail stays at your providers. A backup keeps the list of your mailboxes, their passwords and your login, so that you do not have to connect everything again.

```
docker compose stop parcel
docker compose run --rm --no-deps -T parcel tar -C /data --exclude=./vault.key -cz . > parcel-backup.tar.gz
docker compose start parcel
```

The copy holds your mail, so keep it as safe as the mail itself. The passwords of the mailboxes are in it too, but locked. Only the key in `.env` opens them, so **keep the key somewhere else than the backup**.

To go back to a backup, on this server or a new one, put `.env` into `deploy` again and run:

```
docker compose build
docker compose stop parcel
docker compose run --rm --no-deps -T parcel sh -c 'rm -f /data/*.db-wal /data/*.db-shm && tar -C /data -xz' < parcel-backup.tar.gz
docker compose up -d
```

| File in the data folder    | What it is                                                       |
| -------------------------- | ---------------------------------------------------------------- |
| `parcel.db`, `parcel.db-*` | Mailboxes and mail                                               |
| `login.db`, `login.db-*`   | The login of the website                                         |
| `vault`                    | Passwords of the mailboxes, locked with the key                  |
| `vault.key`                | The key, only if Parcel was started without `PARCEL_KEY` in .env |

**The key lies in the data folder?** Then every copy of the folder can open the passwords. Move it into `.env`:

```
echo "PARCEL_KEY=$(docker compose exec -T parcel cat /data/vault.key)" >> .env
docker compose up -d
docker compose exec parcel rm /data/vault.key
```

**The key is lost?** Nobody can open the passwords any more. Delete `vault`, put a new key into `.env` and sign in to each mailbox again.

## Proton Mail

Proton Mail needs [Proton Mail Bridge](https://proton.me/mail/bridge) and a paid Proton plan. The Bridge has to run on the same server as Parcel. Proton supports it on Ubuntu and Fedora, on ordinary PC processors but not on ARM.

1. Install the Bridge on the server, not in Docker. Without a desktop it also needs a place for its own password, such as `pass` with a GPG key.
2. Run `protonmail-bridge -c`. Type `login` and sign in to Proton. `info` shows the user name and the password for mail apps. `exit` leaves.
3. Let `protonmail-bridge -n` run all the time, for example as a systemd service of the same user.
4. The Bridge only answers programs on the server itself. This line in `.env` puts Parcel and Caddy there too:

   ```
   COMPOSE_FILE=compose.yaml:compose.proton.yaml
   ```

   Then run `docker compose up -d` again. With [your own proxy](#your-own-proxy), the line is `COMPOSE_FILE=compose.yaml:compose.proton.yaml:compose.override.yaml`.

5. Add the mailbox in Parcel with the user name and the password from `info`.

Never open the ports of the Bridge, 1143 and 1025, to the internet.

## Signing in with Google

Gmail works without this section: add the mailbox with an [app password](https://myaccount.google.com/apppasswords). Google offers them once 2-Step Verification is on.

For the button "Sign in with Google" the website needs a client ID of its own. The simple kind, called Personal, works for **one** Gmail account only: the one that creates it. Use app passwords for all others.

1. Sign in to your browser with the Gmail account and open <https://console.cloud.google.com/auth/overview/personal>.
2. If you are asked for a project, choose **Create a new project**.
3. Choose **Web application** and enter this address, with your own name, as the redirect URI. It has to match to the letter:

   ```
   https://mail.example.com/oauth/callback
   ```

4. Leave **Use this client for an AI-powered agent** off, accept the terms and continue.
5. Copy the client ID and the client secret into `.env`. Google shows the secret only once.

   ```
   PARCEL_GOOGLE_CLIENT_ID=…
   PARCEL_GOOGLE_CLIENT_SECRET=…
   ```

6. Run `docker compose up -d`.

Google deletes a client that nobody used for six months, and writes a mail before it does.

## Signing in with Microsoft

Outlook.com, Hotmail and Microsoft 365 have no other way. One client ID is enough for all your Microsoft accounts.

1. Microsoft only gives a client ID to accounts with a directory. If you have none, a [free Azure account](https://azure.microsoft.com/free) creates one. It asks for a phone number and a credit card.
2. Open <https://entra.microsoft.com> and go to **Entra ID**, **App registrations**, **New registration**.
3. Choose any name. Under **Supported account types** choose **Any Entra ID Tenant + Personal Microsoft accounts**. Register.
4. Copy the **Application (client) ID**.
5. Under **Manage**, **Authentication**, add the platform **Web** with this address and your own name. Do not choose "Single-page application", or you have to sign in again every day.

   ```
   https://mail.example.com/oauth/callback
   ```

6. Under **Certificates & secrets**, create a client secret and copy its **value**. Note the day it runs out: you need a new one then.
7. Under **API permissions**, **Add a permission**, **Microsoft Graph**, **Delegated permissions**, choose `IMAP.AccessAsUser.All`, `SMTP.Send`, `Mail.Send` and `offline_access`.
8. Write both into `.env` and run `docker compose up -d`.

   ```
   PARCEL_MICROSOFT_CLIENT_ID=…
   PARCEL_MICROSOFT_CLIENT_SECRET=…
   ```

9. For Outlook.com and Hotmail, open the settings of the mailbox on the web, then **Mail**, **Forwarding and IMAP**, and turn on **Let devices and apps use IMAP**.

A work or school account often needs the permission of its administrator.

## Your own proxy

If a web server already uses ports 80 and 443, leave out Caddy. Create `deploy/compose.override.yaml`, so that only this computer reaches Parcel directly:

```yaml
services:
  parcel:
    ports:
      - "127.0.0.1:4600:4600"
  caddy:
    profiles: [never]
```

Start it with `docker compose up -d --build`. Then send the visitors there. For Caddy:

```
mail.example.com {
	reverse_proxy 127.0.0.1:4600
}
```

For nginx, inside the `server` block with your certificate:

```nginx
location / {
    proxy_pass http://127.0.0.1:4600;
    proxy_http_version 1.1;
    proxy_set_header Host $http_host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    client_max_body_size 50m;
}
```

Every proxy has to:

- speak HTTPS with the visitor,
- pass on the name that the visitor opened (`Host`),
- give Parcel a name of its own. A folder such as `example.com/mail` does not work,
- write the address of the visitor into `X-Forwarded-For`, and be named in `PARCEL_TRUSTED_PROXY`. Otherwise all visitors look like one, and wrong passwords slow down everybody who has not logged in before.

## Without Docker

Build Parcel as [BUILD.md](../BUILD.md) says. Copy `target/release/parcel-server` to `/usr/local/bin` and the folder `ui/dist` to `/usr/local/share/parcel`. Make a key:

```
sudo sh -c 'umask 077; openssl rand -base64 32 > /etc/parcel.key'
```

Then create `/etc/systemd/system/parcel.service`:

```ini
[Unit]
Description=Parcel
Wants=network-online.target
After=network-online.target

[Service]
ExecStart=/usr/local/bin/parcel-server
Environment=PARCEL_PUBLIC_URL=https://mail.example.com
Environment=PARCEL_TRUSTED_PROXY=127.0.0.1
Environment=PARCEL_DATA=/var/lib/parcel
Environment=PARCEL_UI=/usr/local/share/parcel
Environment=PARCEL_KEY_FILE=%d/key
LoadCredential=key:/etc/parcel.key
DynamicUser=yes
StateDirectory=parcel
StateDirectoryMode=0700
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

`sudo systemctl enable --now parcel` starts it, `journalctl -u parcel` shows the code for the first visit. It still needs a proxy with HTTPS, see above. For a new password:

```
sudo PARCEL_DATA=/var/lib/parcel PARCEL_PUBLIC_URL=https://mail.example.com parcel-server reset-password
```

## All settings

They come from the environment. With Docker compose, the keys and client IDs stand in `.env`, everything else is already in `compose.yaml`.

| Variable                                                       | Meaning                                                                                                                                                        | Default          |
| -------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------- |
| `PARCEL_PUBLIC_URL`                                            | The address people open, such as `https://mail.example.com`. Needed as soon as other computers can reach Parcel. `http://` only works for `localhost`          |                  |
| `PARCEL_LISTEN`                                                | Where the server waits for visitors                                                                                                                            | `127.0.0.1:4600` |
| `PARCEL_DATA`                                                  | Folder for the database, the login and the vault with the passwords                                                                                            | `data`           |
| `PARCEL_UI`                                                    | Folder with the built interface                                                                                                                                | `ui/dist`        |
| `PARCEL_KEY` or `PARCEL_KEY_FILE`                              | The key of the vault, or a file that holds it: 32 random bytes in base64, as `openssl rand -base64 32` makes them. Without it, Parcel keeps one in `vault.key` |                  |
| `PARCEL_TRUSTED_PROXY`                                         | Addresses or networks of proxies whose `X-Forwarded-For` counts, separated by commas                                                                           |                  |
| `PARCEL_GOOGLE_CLIENT_ID`, `PARCEL_GOOGLE_CLIENT_SECRET`       | For "Sign in with Google"                                                                                                                                      |                  |
| `PARCEL_MICROSOFT_CLIENT_ID`, `PARCEL_MICROSOFT_CLIENT_SECRET` | For "Sign in with Microsoft"                                                                                                                                   |                  |
| `RUST_LOG`                                                     | How much is logged: `error`, `warn`, `info` or `debug`                                                                                                         | `info`           |

## When something is wrong

`docker compose ps` says whether Parcel is healthy, `docker compose logs parcel` says what happened. Passwords and mail are never in the log.

| What you see                                               | What helps                                                                                                               |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| "Parcel has another address"                               | The address in the browser and `PARCEL_DOMAIN` differ, or your own proxy does not pass on `Host`                         |
| The browser finds no page, or warns of the certificate     | The name does not lead to the server yet, or ports 80 and 443 are closed. `docker compose logs caddy` says why           |
| Parcel stops with "the vault does not open with this key"  | `PARCEL_KEY` in `.env` is not the one Parcel was started with. Put the old one back                                      |
| Google or Microsoft say that the redirect address is wrong | The address there has to be `https://`, your name and `/oauth/callback`, without anything after it                       |
| A T-Online mailbox cannot be reached                       | Telekom sometimes blocks mail apps outside Germany, Austria and Switzerland. The server may have to stand in one of them |

`https://mail.example.com/health` answers `ok` as long as Parcel runs. It says nothing else, so a monitor can use it.
