# Read-only hardware inventory for the physical sysVoid network lab.
# No administrator privileges, no network access, no registry or disk changes.
$ErrorActionPreference = 'Stop'
$devices = @()
foreach ($device in Get-PnpDevice -PresentOnly | Where-Object { $_.Class -eq 'Net' -and $_.InstanceId -match '^PCI\\' }) {
    $ids = Get-PnpDeviceProperty -InstanceId $device.InstanceId -KeyName 'DEVPKEY_Device_HardwareIds'
    $hardware = @()
    foreach ($id in $ids.Data) {
        # Only standard PCI hardware IDs; exclude instance suffixes and serial numbers.
        if ($id -match '^PCI\\VEN_[0-9A-Fa-f]{4}&DEV_[0-9A-Fa-f]{4}(?:&SUBSYS_[0-9A-Fa-f]{8})?(?:&REV_[0-9A-Fa-f]{2})?$') {
            $hardware += $id.ToUpperInvariant()
        }
    }
    if ($hardware.Count -gt 0) {
        $devices += [ordered]@{name=$device.FriendlyName; status=$device.Status; hardware_ids=@($hardware)}
    }
}
[ordered]@{schema='sysvoid-pci-net-inventory-1'; devices=@($devices)} | ConvertTo-Json -Depth 5
