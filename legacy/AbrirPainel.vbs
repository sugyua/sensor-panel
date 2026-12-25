Option Explicit

' Abre o painel novo (Painel.ps1) sem mostrar a janela do console.
' Os arquivos precisam estar juntos na mesma pasta:
' Painel.ps1, Sensors.psm1 e config.json.
Dim shell, fileSystem, folder, scriptPath, command
Set shell = CreateObject("WScript.Shell")
Set fileSystem = CreateObject("Scripting.FileSystemObject")
folder = fileSystem.GetParentFolderName(WScript.ScriptFullName)
scriptPath = fileSystem.BuildPath(folder, "Painel.ps1")
command = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File """ & scriptPath & """"
shell.Run command, 0, False
