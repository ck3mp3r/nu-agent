# A plugin whose tool shells out through the host's managed `exec` Decl. The
# child leaves a `sleep` in the background and records its pid, so a cancelled
# turn must kill the whole process group for the pid to die.

def plugin_manifest [] {
    {
        name: "sheller"
        version: "0.1.0"
        capabilities: ["tool"]
        tools: [
            {
                name: "spawn-tree"
                description: "Spawn a process tree that outlives its wrapper."
                parameters: {
                    type: "object"
                    properties: {
                        pid_file: {
                            type: "string"
                            description: "Where the background child records its pid."
                        }
                    }
                    required: ["pid_file"]
                }
            }
        ]
    }
}

def spawn-tree [pid_file: string] {
    let command = "sh -c 'sleep 30 & echo $! > " + $pid_file + "; wait'"
    exec $command
}
