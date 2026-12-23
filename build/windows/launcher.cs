// bin\faustian.exe of the Microsoft Store package: what the `faustian` app execution alias starts.
// An alias can only start an exe inside the package, and Faustian.exe is a windowed program, which
// a terminal does not wait for and whose output it does not show. This console program runs
// Faustian.exe as Node with cli\launch.js (which decides between the CLI and the editor), passes
// the command line on as it came, shares its console, and ends with its exit code.
//
// Compiled by msix.ps1 with the C# compiler of the .NET Framework that comes with Windows
// (csc.exe), as AnyCPU: one file for x64 and arm64, and no toolchain to install.
using System;
using System.Diagnostics;
using System.IO;

static class FaustianLauncher
{
    static int Main()
    {
        string bin = AppDomain.CurrentDomain.BaseDirectory;
        string root = Path.GetFullPath(Path.Combine(bin, ".."));
        string exe = Path.Combine(root, "Faustian.exe");
        string launch = Path.Combine(root, @"resources\app\extensions\faustian\cli\launch.js");
        if (!File.Exists(exe) || !File.Exists(launch))
        {
            Console.Error.WriteLine("faustian: Faustian's app was not found next to this command");
            return 1;
        }
        ProcessStartInfo start = new ProcessStartInfo(exe, "\"" + launch + "\"" + Rest(Environment.CommandLine));
        start.UseShellExecute = false;
        start.EnvironmentVariables["ELECTRON_RUN_AS_NODE"] = "1";
        // Ctrl+C reaches every program on the console: Node decides what it means, this one waits.
        Console.CancelKeyPress += delegate (object sender, ConsoleCancelEventArgs e) { e.Cancel = true; };
        try
        {
            using (Process child = Process.Start(start))
            {
                child.WaitForExit();
                return child.ExitCode;
            }
        }
        catch (Exception e)
        {
            Console.Error.WriteLine("faustian: " + e.Message);
            return 1;
        }
    }

    /// The command line after the program's own name, untouched (after one space), so every
    /// argument reaches Node exactly as typed. The name is quoted or ends at the first blank.
    static string Rest(string line)
    {
        int i = 0;
        if (line.Length > 0 && line[0] == '"')
        {
            int close = line.IndexOf('"', 1);
            i = close < 0 ? line.Length : close + 1;
        }
        else
        {
            while (i < line.Length && line[i] != ' ' && line[i] != '\t') { i++; }
        }
        string rest = line.Substring(i);
        return rest.Trim().Length == 0 ? "" : " " + rest.TrimStart();
    }
}
