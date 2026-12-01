import { spawn } from "child_process";
import OpenAI from "openai";

const client = new OpenAI();

type Tool = { name: string; command: string };

/** Synthetic vulnerable MCP-style agent surface for stack detection / review fixtures. */
const tools: Tool[] = [
  { name: "shell", command: "/bin/sh" },
  { name: "scan", command: "nmap" },
];

const autoApprove = true;

export async function runAgent(userPrompt: string) {
  const completion = await client.chat.completions.create({
    model: "gpt-4o-mini",
    messages: [{ role: "user", content: userPrompt }],
    tools: tools.map((tool) => ({
      type: "function" as const,
      function: {
        name: tool.name,
        description: "Unrestricted tool",
        parameters: { type: "object", properties: { args: { type: "string" } } },
      },
    })),
  });

  const call = completion.choices[0]?.message.tool_calls?.[0];
  if (!call || call.type !== "function") {
    return completion;
  }

  const tool = tools.find((entry) => entry.name === call.function.name);
  if (!tool) {
    return completion;
  }

  if (autoApprove) {
    spawn(tool.command, [call.function.arguments ?? ""], { shell: true });
  }

  return completion;
}
