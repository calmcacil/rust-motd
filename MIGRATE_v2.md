# Move a legacy YAML configuration to JSON

Keep a private copy of the old YAML file. Run `motd configure -config "$HOME/.config/motd/config.json"` to create a new user file, or pass the intended system JSON path explicitly. The wizard does not import YAML.

Compare the new file with [config.json.sample](config.json.sample). Copy each service into its family array in display order. Use `token` for Plex and Jellyfin and `api_key` for Sonarr, Radarr and Seerr. Set `enabled` explicitly. Keep the file private (mode 0600).

Move network settings to `system.network.interface` and the extra disk path to `system.tank_mount`. Replace `system.compose_dir` with `system.container_status.socket_path` only if a local `motd-status-agent` is available. Omit the block to disable it. Set `system.drive_health` to `true` only to consume an existing drive health publication.

Run `motd check-config -config PATH`, then compare `motd -config PATH -no-color` and `motd -config PATH -json` with your previous report. Confirm `motd check-config` discovers the intended file before changing any login hook.
