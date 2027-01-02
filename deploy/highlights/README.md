# Tournament highlights

The VPS runs ts-highlights.timer at minute 20 of each hour. Edit
`/etc/taikyoku/highlights.json` on the server as root. Keep it mode 0600.
The service reads it anew on each run. Never put live settings in Git.

- `local` saves text in /var/lib/ts-highlights for 45 days. All modes save a copy.
- `ntfy` requires ntfy_url including the HTTPS topic.
- `email` uses authenticated SMTP over TLS. Supply smtp_host, smtp_ssl_port,
  smtp_user, smtp_password (an app password), sender and recipient.
- Change hours (24-hour integers), timezone, weekly (English weekday and two-digit
  hour), elo_change and upset_gap as needed. Weekly replaces that hour's regular summary.
  Ratings and upsets use the previous report as the baseline. Quiet checks skip delivery.

Install the script under /opt/ts-highlights and the units under /etc/systemd/system.
Use an unprivileged ts-highlights account with read access to the two tournament
JSON files. Set only RUN_DIR in /etc/taikyoku/highlights.env. From the state directory,
as that user with RUN_DIR set, run the script with settings.json and --init to save
the initial baselines, or --preview for a no-send check. Enable the timer after setup.
Review errors with journalctl -u ts-highlights.service. A delivery failure leaves
the previous baseline in place. No catch-up is attempted for missed timer hours.
