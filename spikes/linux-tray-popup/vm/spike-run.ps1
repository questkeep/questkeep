param([Parameter(Mandatory)][string]$HostName, [Parameter(Mandatory)][string]$Name, [string[]]$Env = @())
# (Re)starts the tray test in the VM's desktop session; prints its first log lines.
$envs = ($Env | ForEach-Object { "--setenv=$_" }) -join ' '
$cmd = "systemctl --user stop spike 2>/dev/null; systemctl --user reset-failed spike 2>/dev/null; " +
    "systemd-run --user --quiet --unit=spike --collect $envs sh -c 'exec `$HOME/spike/linux-tray-popup/target/release/linux-tray-popup-spike > `$HOME/spike/$Name.txt 2>&1'; sleep 2; cat ~/spike/$Name.txt"
ssh -o BatchMode=yes $HostName $cmd
