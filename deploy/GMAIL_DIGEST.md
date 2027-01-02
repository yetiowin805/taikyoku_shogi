# Set up Gmail for the Taikyoku digest

**Start here tomorrow.** You only need to do step 1 yourself if you want
Codex to walk you through the rest. Keep the password out of chat. The
[digest PR](https://github.com/yetiowin805/taikyoku_shogi/pull/381) adds
the email program and timer. Neither starts just because the PR merges.

## 1. Create the app password in Google

1. Sign in to the Gmail account you want to send from. It can also receive the digest.
2. Turn on [2-Step Verification](https://myaccount.google.com/signinoptions/two-step-verification).
3. Open [App passwords](https://myaccount.google.com/apppasswords). Check the account in the top corner.
4. Name the app **Taikyoku Shogi**, then click **Create**.
5. Keep the 16-character password window open until step 3. Google shows
   it only once. If you lose it, revoke that entry and create another.

If the option is missing, check [Google's troubleshooting guide](https://support.google.com/accounts/answer/185833).
Managed accounts, security-key-only verification and Advanced Protection can restrict access.

**To resume with Codex**, say “I have the Gmail app password. Follow
deploy/GMAIL_DIGEST.md and help me enter it privately. Send one test
digest to my configured address and wait for me to check it before enabling the timer.”
Never include the password in that message.

## 2. Prepare the VPS

For manual setup, SSH into the tournament VPS as root in your own terminal.
Run the remaining commands there. Check that the digest has been deployed
to the coordinator checkout before continuing. If files are missing, finish
the normal deployment of PR #381 first.

```bash
cd /opt/taikyoku_shogi
ls deploy/tourney_digest.py deploy/systemd/taikyoku-tourney-digest.{service,timer}
grep '^NOTIFY_TO=' /etc/taikyoku/notify.env
```

Confirm the recipient is yours. On Debian or Ubuntu, install the SMTP client
if missing. The digest only needs msmtp and trusted CA certificates.

```bash
apt-get update
apt-get install --no-install-recommends msmtp ca-certificates
```

## 3. Enter the password privately

Run this block in your interactive SSH terminal. At the hidden prompt,
paste the **app password** and press Enter. Spaces are removed automatically.
The command stores the credential in a root-only file on the VPS. It refuses
to overwrite an existing file. If root already has an msmtp configuration,
ask Codex to add a named account to it before running this block.

```bash
python3 -c '
import getpass
import os
import re
from pathlib import Path

os.umask(0o077)
config = Path("/root/.msmtprc")
secret = Path("/etc/taikyoku/digest-gmail.password")
if config.exists() or secret.exists():
    raise SystemExit("Existing configuration found. Stop and review it first.")
sender = input("Sending Gmail address: ").strip()
if not re.fullmatch(r"[A-Za-z0-9._+-]+@gmail[.]com", sender):
    raise SystemExit("Expected a personal Gmail address.")
password = getpass.getpass("Gmail app password (hidden): ").replace(" ", "")
if not re.fullmatch(r"[a-zA-Z0-9]{16}", password):
    raise SystemExit("Expected 16 characters. No files written.")
with secret.open("x") as out:
    print(password, file=out)
with config.open("x") as out:
    print(f"""account taikyoku-digest
host smtp.gmail.com
port 587
auth on
tls on
tls_starttls on
tls_trust_file /etc/ssl/certs/ca-certificates.crt
from {sender}
user {sender}
passwordeval cat {secret}""", file=out)
'
```

Clear your clipboard and close the Google password window. Configure only
the digest service to use this account. This leaves the shared notification
settings alone and uses the existing NOTIFY_TO recipient. The commands read
the sender address from the config created above.

```bash
install -d /etc/systemd/system/taikyoku-tourney-digest.service.d
printf '%s\n' '[Service]' 'EnvironmentFile=/etc/taikyoku/digest.env' > /etc/systemd/system/taikyoku-tourney-digest.service.d/gmail.conf
{
    echo MSMTP_ACCOUNT=taikyoku-digest
    sed -n 's/^user /DIGEST_FROM=/p' /root/.msmtprc
} > /etc/taikyoku/digest.env
```

See [Gmail SMTP settings](https://developers.google.com/workspace/gmail/imap/imap-smtp)
and the [msmtp manual](https://marlam.de/msmtp/msmtp.html).

## 4. Send one test digest

The service sends real mail to NOTIFY_TO. The first successful send becomes
the baseline for later changes. These commands leave the timer disabled on a fresh setup.

```bash
cd /opt/taikyoku_shogi
cp deploy/systemd/taikyoku-tourney-digest.{service,timer} /etc/systemd/system/
systemctl daemon-reload
systemctl start taikyoku-tourney-digest.service
journalctl -u taikyoku-tourney-digest.service -n 15 --no-pager
```

Check your inbox and spam folder for **Taikyoku**. If authentication fails,
check the sender and app password. Changing your Google account password
revokes app passwords. If the connection times out, check outbound TCP port
587 with the VPS provider. A second run skips sending until a digest trigger fires.

## 5. Turn on the schedule after the email arrives

```bash
systemctl enable --now taikyoku-tourney-digest.timer
systemctl list-timers --all taikyoku-tourney-digest.timer
```

Check the next run time. The server may display UTC. The schedule is every
two hours from 8 AM through 10 PM Pacific, including both endpoints.
Checks include overnight changes. Email goes out for SCC1 arrivals, a leader change,
a top-ten move of at least 100 Elo or 24 hours since the previous delivery.

To pause, run `systemctl disable --now taikyoku-tourney-digest.timer`.
To remove Gmail access, also revoke **Taikyoku Shogi** on the Google
App passwords page.
