const LEVELS = [
  "INFO",
  "WARN",
  "DEBUG",
  "ERROR",
] as const;

type LEVEL = typeof LEVELS[number];

const format = (message: string, level: LEVEL, items: unknown[] = []) => {
  const timestamp = new Date().toISOString();
  return `[${level}] ${timestamp} - ${message}${items.length > 0 ? `: ${items.map(String).join(" ")}` : ""}`;
};

const formatTerminal = (message: string, level: LEVEL, items: unknown[]) => {
  const colors: Record<LEVEL, string> = {
    INFO: "\x1b[32m",
    WARN: "\x1b[33m",
    DEBUG: "\x1b[36m",
    ERROR: "\x1b[31m",
  };
  return format(message, level, items).replace(`[${level}]`, `${colors[level]}[${level}]\x1b[0m`);
};

const writeToFile = (message: string, level: LEVEL, items: unknown[]) => {
  const formattedMessage = format(message, level, items);
  const timestamp = new Date().toISOString();
  const file = Bun.file(`logs/${timestamp}.log`);
  Bun.write(file, formattedMessage);
};

export const logger = {
  info: (message: string, ...items: unknown[]) => {
    console.log(formatTerminal(message, "INFO", items));
    writeToFile(message, "INFO", items);
  },
  warn: (message: string, ...items: unknown[]) => {
    console.log(formatTerminal(message, "WARN", items));
    writeToFile(message, "WARN", items);
  },
  debug: (message: string, ...items: unknown[]) => {
    console.log(formatTerminal(message, "DEBUG", items));
    writeToFile(message, "DEBUG", items);
  },
  error: (message: string, ...items: unknown[]) => {
    console.log(formatTerminal(message, "ERROR", items));
    writeToFile(message, "ERROR", items);
  },
};
