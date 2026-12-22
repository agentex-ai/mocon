package org.json;

import java.util.LinkedHashMap;
import java.util.Map;

public class JSONObject {
    private final Map<String, Object> map = new LinkedHashMap<>();

    public JSONObject put(String key, Object value) {
        map.put(key, value);
        return this;
    }

    public JSONObject put(String key, int value) {
        map.put(key, value);
        return this;
    }

    public JSONObject put(String key, double value) {
        map.put(key, value);
        return this;
    }

    public int length() {
        return map.size();
    }

    public JSONArray getJSONArray(String key) {
        return (JSONArray) map.get(key);
    }

    public String toString(int indentFactor) {
        return toJsonString(indentFactor, 0);
    }

    String toJsonString(int indentFactor, int indent) {
        StringBuilder sb = new StringBuilder("{");
        String pad = indentFactor > 0 ? "\n" + " ".repeat(indent + indentFactor) : "";
        String closePad = indentFactor > 0 ? "\n" + " ".repeat(indent) : "";
        int i = 0;
        for (Map.Entry<String, Object> e : map.entrySet()) {
            if (i++ > 0) sb.append(',');
            sb.append(pad).append(quote(e.getKey())).append(indentFactor > 0 ? ": " : ":")
              .append(formatValue(e.getValue(), indentFactor, indent + indentFactor));
        }
        if (!map.isEmpty()) sb.append(closePad);
        sb.append('}');
        return sb.toString();
    }

    static String formatValue(Object v, int indentFactor, int indent) {
        if (v == null) return "null";
        if (v instanceof Number || v instanceof Boolean) return String.valueOf(v);
        if (v instanceof JSONObject) return ((JSONObject) v).toJsonString(indentFactor, indent);
        if (v instanceof JSONArray) return ((JSONArray) v).toJsonString(indentFactor, indent);
        return quote(String.valueOf(v));
    }

    static String quote(String s) {
        StringBuilder sb = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"': sb.append("\\\""); break;
                case '\\': sb.append("\\\\"); break;
                case '\b': sb.append("\\b"); break;
                case '\f': sb.append("\\f"); break;
                case '\n': sb.append("\\n"); break;
                case '\r': sb.append("\\r"); break;
                case '\t': sb.append("\\t"); break;
                default:
                    if (c < ' ') sb.append(String.format("\\u%04x", (int) c));
                    else sb.append(c);
            }
        }
        sb.append('"');
        return sb.toString();
    }

    @Override
    public String toString() {
        return toJsonString(0, 0);
    }
}
