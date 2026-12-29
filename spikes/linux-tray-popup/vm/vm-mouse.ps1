param(
    [Parameter(Mandatory)][string]$VMName,
    [Parameter(Mandatory)][int]$X,
    [Parameter(Mandatory)][int]$Y,
    [ValidateSet('none', 'left', 'right', 'middle')][string]$Button = 'none'
)
# Moves (and clicks) the Hyper-V synthetic mouse of a VM, from the host.
$ns = 'root\virtualization\v2'
$vm = Get-CimInstance -Namespace $ns -ClassName Msvm_ComputerSystem -Filter "ElementName='$VMName'"
if (-not $vm) { throw "no VM $VMName" }
$mouse = Get-CimAssociatedInstance -InputObject $vm -ResultClassName Msvm_SyntheticMouse
if (-not $mouse) { throw "no synthetic mouse on $VMName" }
$r = Invoke-CimMethod -InputObject $mouse -MethodName SetAbsolutePosition -Arguments @{ HorizontalPosition = $X; VerticalPosition = $Y }
"move ($X, $Y): $($r.ReturnValue)"
if ($Button -ne 'none') {
    Start-Sleep -Milliseconds 150
    $index = @{ left = 1; right = 2; middle = 3 }[$Button]
    $r = Invoke-CimMethod -InputObject $mouse -MethodName ClickButton -Arguments @{ ButtonIndex = $index }
    "click $Button ($index): $($r.ReturnValue)"
}
