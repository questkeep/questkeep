param([Parameter(Mandatory)][string]$VMName, [Parameter(Mandatory)][string[]]$Keys)
# Presses keys on a VM's Hyper-V keyboard, from the host. Names: Left Right Up Down Enter Escape Tab.
$codes = @{ Left = 0x25; Up = 0x26; Right = 0x27; Down = 0x28; Enter = 0x0D; Escape = 0x1B; Tab = 0x09 }
$ns = 'root\virtualization\v2'
$vm = Get-CimInstance -Namespace $ns -ClassName Msvm_ComputerSystem -Filter "ElementName='$VMName'"
$kb = Get-CimAssociatedInstance -InputObject $vm -ResultClassName Msvm_Keyboard
foreach ($k in $Keys) {
    $r = Invoke-CimMethod -InputObject $kb -MethodName TypeKey -Arguments @{ KeyCode = [uint32]$codes[$k] }
    "key ${k}: $($r.ReturnValue)"
    Start-Sleep -Milliseconds 200
}
