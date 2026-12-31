# Demo stack

A throwaway Compose project, `drydock-demo`, for trying Drydock without
touching real containers. Run these from this folder.

PowerShell:

```powershell
$env:BROKEN_FAIL = "0"; docker compose -f compose.yaml -f compose.broken.yaml up -d --build; Remove-Item Env:BROKEN_FAIL
```

bash:

```sh
BROKEN_FAIL=0 docker compose -f compose.yaml -f compose.broken.yaml up -d --build
```

| Service | What to try |
| --- | --- |
| `web` | Change `web/version.txt`, press Rebuild, read the new version in Logs |
| `cache` | Update pulls the pinned image; Rebuild is not offered |
| `worker` | Logs a line every second |
| `broken` | Rebuild fails and the old container keeps running |
| `slow` | Rebuild from scratch takes 30 seconds, long enough to press Cancel |

Remove it all afterwards:

```sh
docker compose -f compose.yaml -f compose.broken.yaml down --rmi local
```
