# A plain window standing in for whatever app the user was in.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form -Property @{ Text = 'Quarterly figures'; Width = 700; Height = 360; StartPosition = 'Manual'; Location = '80,80'; BackColor = 'White' }
$f.Controls.Add((New-Object Windows.Forms.Label -Property @{ Text = "Invoice 48213`nTotal due 1,960 euros"; Dock = 'Fill'; Font = (New-Object Drawing.Font 'Segoe UI', 26) }))
[void]$f.ShowDialog()
