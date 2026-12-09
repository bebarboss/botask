import { describe, expect, test } from "bun:test";
import {
  DOCASK_MCP_DEFAULT_URL,
  DOCASK_MCP_DOCKER_URL,
  DOCASK_MCP_PORT,
  docaskMcpUrlForReach,
  isDocaskMcpAddress,
  normalizeMcpAddress,
} from "./botask-docask";

describe("botask-docask MCP addresses", () => {
  test("loopback and docker URLs use port 8790", () => {
    expect(DOCASK_MCP_DEFAULT_URL).toContain(`:${DOCASK_MCP_PORT}/mcp`);
    expect(DOCASK_MCP_DOCKER_URL).toContain("host.docker.internal");
    expect(docaskMcpUrlForReach("loopback")).toBe(DOCASK_MCP_DEFAULT_URL);
    expect(docaskMcpUrlForReach("docker")).toBe(DOCASK_MCP_DOCKER_URL);
  });

  test("normalize strips trailing slashes", () => {
    expect(normalizeMcpAddress("http://127.0.0.1:8790/mcp/")).toBe(
      "http://127.0.0.1:8790/mcp",
    );
  });

  test("isDocaskMcpAddress matches loopback, docker, and custom host on :8790", () => {
    expect(isDocaskMcpAddress(DOCASK_MCP_DEFAULT_URL)).toBe(true);
    expect(isDocaskMcpAddress(DOCASK_MCP_DOCKER_URL)).toBe(true);
    expect(isDocaskMcpAddress("http://10.0.2.2:8790/mcp")).toBe(true);
    expect(isDocaskMcpAddress("http://127.0.0.1:8788/mcp")).toBe(false);
    expect(isDocaskMcpAddress("http://127.0.0.1:8790/health")).toBe(false);
  });
});
