let csrf = "";
export function setCSRF(value: string) {
  csrf = value;
}
export async function api(path: string, options: RequestInit = {}) {
  const response = await fetch("/api/v1" + path, {
    ...options,
    headers: {
      ...(options.body !== undefined && !(options.body instanceof FormData)
        ? { "Content-Type": "application/json" }
        : {}),
      "x-csrf-token": csrf,
      ...options.headers,
    },
  });
  const result = await response.json();
  if (!response.ok)
    throw new Error(result.error?.message || "Request failed. Please retry.");
  return result;
}
