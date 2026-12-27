# Winy on company PCs

## Require updates

One value makes updates mandatory, for Group Policy, Intune or any other tool that writes the registry:

```powershell
reg add HKLM\SOFTWARE\Policies\Winy /v ForceUpdates /t REG_DWORD /d 1 /f
```

- Updates install by themselves within about an hour. "Automatic updates" and "Ask before installing" are locked in both windows, and `Winy.exe autoupdate off` and `autoupdate notify on` are refused.
- A person who had switched updates off before gets them again at the next hourly check. If updates were switched off with a version from before this policy existed, run `Winy.exe autoupdate on` once on that PC: those versions stopped the hourly task.
- The policy holds for standard accounts. Somebody with administrator rights on the PC can remove it, like any other setting of Windows. `audit --json` then shows it.

## When a patch is really in use

A program that is open goes on with the old version until it is started again.

| Program | Started again |
|---|---|
| File search | at once |
| Bar, desktop, start window | when nobody has touched the PC for ten minutes and nothing runs in full screen |
| Everything with a window | when the person closes it |
| All of them, after a critical update | after 24 hours. A message says so when the update is in, and again shortly before |

After those 24 hours every program is asked to close the way Windows asks at a sign-out. Winypad puts its texts away and opens again with them. A drawing that is not saved, a copy, a transfer or a recording in progress is not cut off: that program stays, is asked again every hour, and the event log says which one it is.

## See whether a PC is held back

```powershell
& "$env:ProgramFiles\Winy\Winy.exe" audit --json
```

Run it as administrator. `updates.status` is one of `up_to_date`, `pending`, `waiting_for_person`, `restart_needed`, `failing`, `off`, `blocked` (the hourly task is missing or switched off), `not_checked_lately` (no check worked for three days) and `not_installed`. `running` lists every Winy program with the version that it really runs.

Event log: Application, source `Winy`.

| Number | Meaning |
|---|---|
| 1 | Winy was updated |
| 2 | updates were switched off |
| 3 | updates were switched on again |
| 4 | updates ask before they install |
| 5 | the check failed three times in a row, then once a day |
| 6 | somebody tried to switch off updates that the policy requires |
| 7 | a critical update is in, programs still run the old version |
| 8 | a program still runs the old version after the deadline |
| 9 | Windows settings that send data were on again, for example after an upgrade, and were switched off |

## Files that Defender sends to Microsoft

Defender sends files it finds suspicious to Microsoft. A document with client data can be among them. Winy leaves this on, because it helps to recognise new malware. A company that may not let such files out can stop only the sending:

```powershell
reg add HKLM\SOFTWARE\Policies\Winy /v NoDefenderSamples /t REG_DWORD /d 1 /f
```

The antivirus stays on, with its signatures and the check against the cloud. The cost: malware that nobody has seen before may be recognised later, on this PC and on others. Without the value the setting goes back to what it was, within an hour. Needs the component "Turn off the junk" (`debloat`).

## Mark a release as critical

Write `[critical]` in the message of a commit, or tick "critical" in Actions > release > Run workflow. The mark is part of the signed manifest.
