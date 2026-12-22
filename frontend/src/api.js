import axios from "axios";

const BASE_URL =
  import.meta.env.VITE_API_URL ||
  (import.meta.env.PROD ? "/api" : "http://127.0.0.1:3000/api");
const TOKEN_KEY = "rooms_token";

export const getToken = () => localStorage.getItem(TOKEN_KEY);
export const setToken = (token) => {
  if (token) localStorage.setItem(TOKEN_KEY, token);
  else localStorage.removeItem(TOKEN_KEY);
};

const client = axios.create({
  baseURL: BASE_URL,
  headers: { "Content-Type": "application/json" },
});

client.interceptors.request.use((config) => {
  const token = getToken();
  if (token) config.headers.Authorization = `Bearer ${token}`;
  return config;
});

export async function api(method, path, body) {
  try {
    const response = await client.request({ method, url: path, data: body });
    return response.data.data;
  } catch (error) {
    if (error.response) {
      const requestError = new Error(
        error.response.data?.message || `Request failed (${error.response.status})`,
      );
      requestError.status = error.response.status;
      throw requestError;
    }
    if (error.request) {
      throw new Error("Cannot reach the backend. Check that the Rust API is running.");
    }
    throw error;
  }
}
