package org.json;

import java.util.ArrayList;
import java.util.List;

public class JSONArray {
    private final List<Object> items = new ArrayList<>();

    public JSONArray put(Object value) {
        items.add(value);
        return this;
    }

    public int length() {
        return items.size();
    }

    public String getString(int index) {
        Object v = items.get(index);
        return v == null ? "" : String.valueOf(v);
    }

    public JSONArray getJSONArray(int index) {
        return (JSONArray) items.get(index);
    }

    String toJsonString(int indentFactor, int indent) {
        StringBuilder sb = new StringBuilder("[");
        String pad = indentFactor > 0 ? "\n" + " ".repeat(indent + indentFactor) : "";
        String closePad = indentFactor > 0 ? "\n" + " ".repeat(indent) : "";
        for (int i = 0; i < items.size(); i++) {
            if (i > 0) sb.append(',');
            sb.append(pad).append(JSONObject.formatValue(items.get(i), indentFactor, indent + indentFactor));
        }
        if (!items.isEmpty()) sb.append(closePad);
        sb.append(']');
        return sb.toString();
    }

    @Override
    public String toString() {
        return toJsonString(0, 0);
    }
}
