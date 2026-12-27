# What Windows still sends, and what Winy does about it

For every edition, Home and Pro first. Part of the component "Turn off the junk" (`debloat`).

## On the PC itself

So it works on any network, also in a café.

| Layer | What it does |
|---|---|
| Settings and policies | telemetry to the minimum, no advertising ID, no activity history, no typing or speech data, error reports off (`plugins/debloat/src/catalog.rs`) |
| Services and tasks | DiagTrack, error reporting and the tasks that collect data are switched off |
| DNS client of Windows | names that end in `.events.data.microsoft.com`, `.events.data.msn.com`, `.telemetry.microsoft.com` and the older `vortex` names do not resolve |
| Firewall of Windows | DiagTrack, error reporting, CompatTelRunner and DeviceCensus may not go out, should one of them start all the same |
| Hourly check | what Windows switches on again, for example after an upgrade, is switched off again and written to the event log (Application, `Winy`, number 9) |

The settings of a user go to every account: those that sign in get them within an hour, new ones start with them. What a person switches on again in Settings stays, also after an upgrade of Windows.

Uninstalling the component puts back every setting, service, task and rule. The hosts file is not used: Defender reports Microsoft names in it as an attack.

## What Winy does not stop

- **The data that Microsoft calls required.** On Home and Pro there is no setting that switches it off. That is a limit of Windows, not a mistake of the person who uses it. The block of the addresses is meant for exactly this rest. How much still gets through has not been measured from outside a PC yet, see below.
- **Windows Update, Defender, SmartScreen, certificate lists.** Without them the PC is easier to attack.
- **`settings-win.data.microsoft.com`.** Microsoft also takes back broken updates through it.
- **Programs with a DNS of their own**, such as a browser with secure DNS: they do not ask Windows for addresses. For Edge and Office there are policies instead.
- **Microsoft programs that are installed**: Store, OneDrive, Teams, Office, Edge.

Side effect: achievements of Xbox games may be missing, they use the same addresses.

On a PC that is watched over by Defender for Endpoint, the company product, the addresses and DiagTrack are left alone: it reports through them.

## See for yourself

```powershell
& "$env:ProgramFiles\Winy\Winy.exe" audit --json
```

`windows.blocked.still_resolve` tries the addresses at that moment, `windows.switched_on_again` lists what is not off, `windows.accounts` shows each account, `windows.still_connects` what goes on.

## Measure it from outside

A PC cannot prove what it does not send, its router can. Not done yet; results will be published here as they are, with what still gets through.

1. On the router (OpenWrt, OPNsense, pfSense or any with `tcpdump`), capture only this PC: `tcpdump -i br-lan -w before.pcap host <address of the PC>`.
2. A fresh Windows without Winy: 24 hours, with the same few restarts and programs as in step 3.
3. Install Winy, restart, and capture another 24 hours to `after.pcap`.
4. Compare the names: `tshark -r after.pcap -Y "dns.qry.name or tls.handshake.extensions_server_name" -T fields -e dns.qry.name -e tls.handshake.extensions_server_name | sort | uniq -c | sort -rn`.
5. Do it once on Home and once on Pro. Publish the lists of names, not the captures: they contain everything else that was done on the PC.

## Without Microsoft Edge

**Settings > Apps** offers to remove Edge, next to Copilot, Teams and OneDrive. As administrator: `Winy.exe edge off`.

- First another browser has to be installed and open the links. Winy says so when that is not the case. Passwords and favorites in Edge are
  not moved: export them, or import them in the other browser, before.
- Outside the EU Windows does not offer this. Winy sets the value with which Edge's own installer agrees.
- Updates of Windows can bring Edge back. Winy looks every hour and removes it again, also when a person installed it: use **Allow it again**
  first. It stays when no other browser is left for all accounts.
- **WebView2 stays.** It is the part of Edge that other programs show their pages with, such as Outlook and Teams. Those programs still
  contact Microsoft through it.
- To have Edge again: **Allow it again** in the same place (`Winy.exe edge back`), then install it from Microsoft's site.
