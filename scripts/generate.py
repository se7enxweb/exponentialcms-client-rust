#!/usr/bin/env python3
"""Generates the Rust client from one of the kernel's contracts.

Reads schema/exponential-$CONTRACT.openapi.json (OpenAPI 3.1; CONTRACT=core|extended, default extended for this
client) and writes src/models.rs (the schemas as serde types) and
src/requests.rs (one request builder per operation, with its methods on Client and blocking::Client). Never edit those
two files: change this generator and run scripts/generate.sh.

A construct of the contract this generator does not know is an error, never a guess: when the kernel's contract
starts using one, CI fails here and the generator learns it in the same pull request.
"""
import json
import os
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CONTRACT = os.environ.get("CONTRACT", "extended")
if CONTRACT not in ("core", "extended"):
    sys.exit(f"FAIL CONTRACT={CONTRACT}: use core or extended")
SCHEMA = ROOT / "schema" / f"exponential-{CONTRACT}.openapi.json"
SOURCE = ROOT / "schema" / "SOURCE.json"
DOC_KEYS = {"description", "format", "minimum", "maximum", "deprecated", "example", "examples", "title", "default",
            # validation keywords: the server checks them, the types do not carry them
            "pattern", "minLength", "maxLength", "minItems", "maxItems", "uniqueItems", "exclusiveMinimum",
            "exclusiveMaximum", "multipleOf"}
METHODS = ("get", "post", "put", "patch", "delete")
RUST_RAW = {"type", "ref", "match", "fn", "mod", "use", "impl", "trait", "struct", "enum", "loop", "move", "mut",
            "pub", "static", "const", "where", "async", "await", "dyn", "abstract", "become", "box", "do", "final",
            "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "in", "for", "if", "else",
            "while", "break", "continue", "return", "let", "as", "extern", "unsafe", "true", "false", "gen"}
RUST_NO_RAW = {"self", "Self", "super", "crate"}
STD_OPTION = "::std::option::Option"


def fail(message):
    print(f"FAIL {message}", file=sys.stderr)
    sys.exit(1)


def words(name):
    text = re.sub(r"[^A-Za-z0-9]+", " ", name)
    text = re.sub(r"([a-z0-9])([A-Z])", r"\1 \2", text)
    text = re.sub(r"([A-Z]+)([A-Z][a-z])", r"\1 \2", text)
    return [w.lower() for w in text.split()]


def pascal(name):
    return "".join(w[:1].upper() + w[1:] for w in words(name))


def snake(name):
    ident = "_".join(words(name))
    if ident in RUST_NO_RAW:
        return ident + "_"
    if ident in RUST_RAW:
        return "r#" + ident
    return ident


def plain(ident):
    return ident[2:] if ident.startswith("r#") else ident


def doc(text, indent=""):
    """A rustdoc comment: the contract's prose, with HTML and link brackets escaped so rustdoc reads it as text."""
    text = (text or "").strip()
    text = text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    text = text.replace("[", "\\[").replace("]", "\\]")
    text = re.sub(r"(https?://[^\s)]+)", r"<\1>", text)
    lines = []
    for line in text.splitlines() or [""]:
        lines.append(f"{indent}///{(' ' + line) if line.strip() else ''}")
    return "\n".join(lines)


def check_keys(schema, allowed, where):
    unknown = set(schema) - allowed - DOC_KEYS
    unknown = {k for k in unknown if not k.startswith("x-")}
    if unknown:
        fail(f"{where}: the generator does not know {sorted(unknown)}")


class Contract:
    def __init__(self, document):
        self.document = document
        self.types = {}  # name -> ("struct", fields, description) | ("enum", values, description, open) | ("alias", ir, description)
        self.param_enums = set()
        components = document.get("components", {})
        self.schemas = components.get("schemas", {})
        self.parameters = components.get("parameters", {})
        for name, schema in self.schemas.items():
            self.component(name, schema)
        self.operations = [self.operation(path, method, op)
                           for path, item in document["paths"].items()
                           for method, op in item.items() if method in METHODS]

    def register(self, name, entry):
        if name in self.types:
            fail(f"two types are named {name}")
        self.types[name] = entry

    def component(self, name, schema):
        if "allOf" in schema:
            check_keys(schema, {"allOf"}, name)
            parts = schema["allOf"]
            if len(parts) != 1 or set(parts[0]) != {"$ref"}:
                fail(f"{name}: allOf is supported with one $ref only")
            self.register(name, ("alias", ("ref", self.ref_name(parts[0]["$ref"])), schema.get("description")))
            return
        ir = self.parse(schema, name, open_enums=True)
        if ir != ("ref", name) and ir != ("enum", name):
            self.register(name, ("alias", ir, schema.get("description")))

    def ref_name(self, ref):
        prefix = "#/components/schemas/"
        if not ref.startswith(prefix) or ref[len(prefix):] not in self.schemas:
            fail(f"unknown $ref {ref}")
        return ref[len(prefix):]

    def parse(self, schema, hint, open_enums):
        """The type of a schema: ("int"), ("num"), ("bool"), ("str"), ("datetime"), ("ref", name), ("enum", name),
        ("list", ir), ("map"), ("null", ir)."""
        if "$ref" in schema:
            check_keys(schema, {"$ref"}, hint)
            return ("ref", self.ref_name(schema["$ref"]))
        if "oneOf" in schema:
            check_keys(schema, {"oneOf"}, hint)
            options = schema["oneOf"]
            rest = [o for o in options if o != {"type": "null"}]
            if len(rest) != 1:
                # one of several shapes (an object or a text ...): kept as the JSON value it is
                return ("null", ("any",)) if len(rest) != len(options) else ("any",)
            return ("null", self.parse(rest[0], hint, open_enums))
        kind = schema.get("type")
        nullable = False
        if isinstance(kind, list):
            nullable = "null" in kind
            kinds = [k for k in kind if k != "null"]
            if len(kinds) != 1:
                # a value of several types ("string" or "integer" ...): kept as the JSON value it is
                return ("null", ("any",)) if nullable else ("any",)
            kind = kinds[0]
        if "enum" in schema:
            check_keys(schema, {"type", "enum"}, hint)
            if kind != "string":
                fail(f"{hint}: only string enums are supported")
            values = [v for v in schema["enum"] if v is not None]
            self.register(hint, ("enum", values, schema.get("description"), open_enums))
            if not open_enums:
                self.param_enums.add(hint)
            ir = ("enum", hint)
        elif kind == "integer":
            check_keys(schema, {"type"}, hint)
            ir = ("int",)
        elif kind == "number":
            check_keys(schema, {"type"}, hint)
            ir = ("num",)
        elif kind == "boolean":
            check_keys(schema, {"type"}, hint)
            ir = ("bool",)
        elif kind == "string":
            check_keys(schema, {"type"}, hint)
            ir = ("datetime",) if schema.get("format") == "date-time" else ("str",)
        elif kind == "array":
            check_keys(schema, {"type", "items"}, hint)
            ir = ("list", self.parse(schema["items"], hint + "Item", open_enums))
        elif kind == "object":
            check_keys(schema, {"type", "properties", "required", "additionalProperties"}, hint)
            if "properties" in schema:
                if schema.get("additionalProperties", False) not in (False,) and "additionalProperties" in schema:
                    fail(f"{hint}: properties with additionalProperties are not supported")
                self.struct(hint, schema)
                ir = ("ref", hint)
            else:
                extra = schema.get("additionalProperties", True)
                if extra is True or extra is False:
                    ir = ("map",)
                else:
                    # a map from names to values of one schema
                    ir = ("dict", self.parse(extra, hint + "Value", open_enums))
        elif kind is None and not (set(schema) - DOC_KEYS):
            # a schema without a type (any JSON value)
            ir = ("any",)
        else:
            fail(f"{hint}: the type {kind!r} is not supported")
        return ("null", ir) if nullable else ir

    def struct(self, name, schema):
        required = set(schema.get("required", []))
        fields = []
        self.register(name, ("struct", fields, schema.get("description")))
        for prop, sub in schema["properties"].items():
            ir = self.parse(sub, name + pascal(prop), open_enums=True)
            fields.append({"wire": prop, "ir": ir, "required": prop in required,
                           "description": sub.get("description"), "deprecated": sub.get("deprecated", False)})
        unknown = required - set(schema["properties"])
        if unknown:
            fail(f"{name}: required names unknown properties {sorted(unknown)}")

    def parameter(self, param, op_name):
        component = None
        if "$ref" in param:
            prefix = "#/components/parameters/"
            ref = param["$ref"]
            if not ref.startswith(prefix) or ref[len(prefix):] not in self.parameters:
                fail(f"unknown parameter {ref}")
            component = ref[len(prefix):]
            param = self.parameters[component]
        check_keys(param, {"name", "in", "required", "schema", "style", "explode"}, f"{op_name} parameter")
        if param["schema"].get("type") == "array" and (param.get("style", "form") != "form" or param.get("explode", True)):
            fail(f"{op_name}: the list parameter {param['name']} is supported as style form, explode false only")
        where = param["in"]
        if where not in ("path", "query", "header"):
            fail(f"{op_name}: parameters in {where} are not supported")
        hint = component if component else op_name + pascal(param["name"])
        if hint in self.types and self.types[hint][0] == "enum" and hint in self.param_enums:
            ir = ("enum", hint)
        else:
            ir = self.parse(param["schema"], hint, open_enums=False)
        if ir[0] == "null":
            ir = ir[1]
        if ir[0] in ("map", "dict", "null", "ref", "any") or (ir[0] == "list" and ir[1][0] in ("list", "map", "dict", "null", "ref", "any")):
            fail(f"{op_name}: the parameter {param['name']} has a type that is not supported")
        return {"wire": param["name"], "in": where, "required": where == "path" or param.get("required", False),
                "ir": ir, "description": param.get("description")}

    def operation(self, path, method, op):
        check_keys(op, {"operationId", "tags", "summary", "parameters", "responses", "security", "requestBody"}, path)
        op_id = op.get("operationId") or fail(f"{path}: no operationId")
        params = [self.parameter(p, pascal(op_id)) for p in op.get("parameters", [])]
        body = None
        if "requestBody" in op:
            request = op["requestBody"]
            check_keys(request, {"required", "content"}, f"{op_id} requestBody")
            if set(request["content"]) != {"application/json"}:
                fail(f"{op_id}: only application/json request bodies are supported")
            body = {"ir": self.parse(request["content"]["application/json"]["schema"], pascal(op_id) + "Request",
                                     open_enums=True),
                    "required": request.get("required", False),
                    "description": request.get("description")}
        ok = op["responses"].get("200") or fail(f"{op_id}: no 200 answer")
        content = ok.get("content", {}).get("application/json") or fail(f"{op_id}: the 200 answer is not JSON")
        result = self.parse(content["schema"], pascal(op_id) + "Result", open_enums=True)
        segments = []
        for segment in path.strip("/").split("/"):
            match = re.fullmatch(r"\{(.+)\}", segment)
            if match:
                found = [p for p in params if p["in"] == "path" and p["wire"] == match.group(1)]
                if len(found) != 1:
                    fail(f"{op_id}: the path parameter {segment} is not described")
                segments.append(("param", found[0]))
            else:
                segments.append(("literal", segment))
        return {"id": op_id, "path": path, "method": method.upper(), "summary": op.get("summary"),
                "description": op.get("description"), "params": params, "body": body, "result": result,
                "segments": segments}


def rust_type(ir, prefix=""):
    kind = ir[0]
    if kind == "int":
        return "i64"
    if kind == "num":
        return "f64"
    if kind == "bool":
        return "bool"
    if kind in ("str", "datetime"):
        return "String"
    if kind in ("ref", "enum"):
        return prefix + ir[1]
    if kind == "list":
        return f"Vec<{rust_type(ir[1], prefix)}>"
    if kind == "map":
        return "serde_json::Map<String, serde_json::Value>"
    if kind == "dict":
        return f"std::collections::BTreeMap<String, {rust_type(ir[1], prefix)}>"
    if kind == "any":
        return "serde_json::Value"
    if kind == "null":
        return f"{STD_OPTION}<{rust_type(ir[1], prefix)}>"
    fail(f"no Rust type for {ir}")


def variant(value):
    name = pascal(value)
    if not name or not name[0].isalpha():
        name = "V" + name
    return name


def models(contract, source):
    out = [HEADER.format(**source), "",
           "//! The schemas of the contract as serde types.",
           "//!",
           "//! The value types (`Image`, `RichText`, `Price` ...) are what the `fields` of a [`Content`] hold; read one",
           "//! with [`ContentBase::field`]. A schema enum has an `Unknown` variant for values a newer installation",
           "//! may send.",
           "",
           "use serde::{Deserialize, Serialize};",
           "",
           doc("The schema hash of the contract this client was generated from (`X-Exponential-Schema`)."),
           f"pub const SCHEMA_HASH: &str = {json.dumps(source['schemaHash'])};",
           ""]
    for name, entry in contract.types.items():
        if entry[0] == "struct":
            _, fields, description = entry
            out.append(doc(description or f"The `{name}` schema of the contract."))
            out.append("#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]")
            out.append(f"pub struct {name} {{")
            for field in fields:
                ident = snake(field["wire"])
                text = field["description"] or f"`{field['wire']}`."
                if "datetime" in repr(field["ir"]):
                    text += " A date and time as RFC 3339 text (`2026-12-04T10:00:00+00:00`)."
                out.append(doc(text, "    "))
                if field["deprecated"]:
                    out.append("    #[deprecated]")
                attrs = []
                if plain(ident) != field["wire"]:
                    attrs.append(f"rename = {json.dumps(field['wire'])}")
                ir = field["ir"]
                if not field["required"]:
                    if ir[0] == "list":
                        attrs.append('default, skip_serializing_if = "Vec::is_empty"')
                    elif ir[0] == "map":
                        attrs.append('default, skip_serializing_if = "serde_json::Map::is_empty"')
                    elif ir[0] == "dict":
                        attrs.append('default, skip_serializing_if = "std::collections::BTreeMap::is_empty"')
                    elif ir[0] == "any":
                        attrs.append('default, skip_serializing_if = "serde_json::Value::is_null"')
                    else:
                        if ir[0] != "null":
                            ir = ("null", ir)
                        attrs.append(f'default, skip_serializing_if = "{STD_OPTION}::is_none"')
                elif ir[0] == "null":
                    attrs.append("default")
                if attrs:
                    out.append(f"    #[serde({', '.join(attrs)})]")
                out.append(f"    pub {ident}: {rust_type(ir)},")
            out.append("}")
            out.append("")
        elif entry[0] == "enum":
            _, values, description, is_open = entry
            out.append(doc(description or f"The values of `{name}`."))
            derives = "Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize"
            if is_open:
                derives += ", Default"
            out.append(f"#[derive({derives})]")
            out.append(f"pub enum {name} {{")
            for value in values:
                out.append(doc(f"`{value}`", "    "))
                out.append(f"    #[serde(rename = {json.dumps(value)})]")
                out.append(f"    {variant(value)},")
            if is_open:
                out.append("    /// A value this version of the client does not know.")
                out.append("    #[default]")
                out.append("    #[serde(other)]")
                out.append("    Unknown,")
            out.append("}")
            out.append("")
            out.append(f"impl {name} {{")
            out.append("    /// The value as the API writes it.")
            out.append("    pub fn as_str(&self) -> &'static str {")
            out.append("        match self {")
            for value in values:
                out.append(f"            Self::{variant(value)} => {json.dumps(value)},")
            if is_open:
                out.append('            Self::Unknown => "unknown",')
            out.append("        }")
            out.append("    }")
            out.append("}")
            out.append("")
            out.append(f"impl std::fmt::Display for {name} {{")
            out.append("    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {")
            out.append("        f.write_str(self.as_str())")
            out.append("    }")
            out.append("}")
            out.append("")
        else:
            _, ir, description = entry
            out.append(doc(description or f"The `{name}` schema of the contract."))
            out.append(f"pub type {name} = {rust_type(ir)};")
            out.append("")
    return "\n".join(out).rstrip() + "\n"


def setter_type(ir):
    kind = ir[0]
    if kind == "list" and ir[1][0] in ("str", "datetime"):
        return "impl IntoIterator<Item = impl Into<String>>", "value.into_iter().map(Into::into).collect()"
    if kind in ("str", "datetime"):
        return "impl Into<String>", "value.into()"
    return rust_type(ir, "crate::models::"), "value"


def to_query(ir, expr):
    kind = ir[0]
    if kind == "list":
        item = to_query(ir[1], "item").replace("item.clone()", "item.to_string()")
        return f"{expr}.iter().map(|item| {item}).collect::<Vec<_>>().join(\",\")"
    if kind in ("str", "datetime"):
        return f"{expr}.clone()"
    if kind == "enum":
        return f"{expr}.as_str().to_owned()"
    return f"{expr}.to_string()"


def requests(contract, source):
    out = [HEADER.format(**source), "",
           "//! The operations of the contract: one request builder per operation.",
           "//!",
           "//! A method of [`Client`](crate::Client) makes the builder; the optional parameters are chained calls,",
           "//! and `.await` sends it and gives the value. `send_with_meta()` gives the value with the headers of the",
           "//! answer (ETag, schema hash, cache tags). With the `blocking` feature the same builders come from",
           "//! `blocking::Client` and are sent with `send()`.",
           "",
           "use std::borrow::Cow;",
           "use std::future::{Future, IntoFuture};",
           "use std::pin::Pin;",
           "",
           "use crate::shared::RequestSpec;",
           "use crate::{Response, Result};",
           "",
           "type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;",
           ""]
    client_methods = []
    for op in contract.operations:
        name = pascal(op["id"])
        method = snake(op["id"])
        result = rust_type(op["result"], "crate::models::")
        required = [p for p in op["params"] if p["required"]]
        optional = [p for p in op["params"] if not p["required"]]
        summary = op["summary"] or op["id"]
        out.append(doc(summary))
        out.append("///")
        out.append(f"/// `{op['method']} {op['path']}` (`{op['id']}`).")
        if op["description"]:
            out.append("///")
            out.append(doc(op["description"]))
        out.append("///")
        out.append(f"/// Made by [`Client::{method}`](crate::Client::{method}).")
        out.append("#[derive(Debug, Clone)]")
        out.append('#[must_use = "a request does nothing until it is awaited or sent"]')
        out.append(f"pub struct {name}<'a, C> {{")
        out.append("    client: &'a C,")
        for p in required:
            out.append(f"    {snake(p['wire'])}: {rust_type(p['ir'], 'crate::models::')},")
        for p in optional:
            out.append(f"    {snake(p['wire'])}: {STD_OPTION}<{rust_type(p['ir'], 'crate::models::')}>,")
        body = op["body"]
        if body:
            body_type = rust_type(body["ir"], "crate::models::")
            out.append(f"    body: {body_type if body['required'] else STD_OPTION + '<' + body_type + '>'},")
        out.append("}")
        out.append("")
        out.append(f"impl<'a, C> {name}<'a, C> {{")
        args = "".join(f", {snake(p['wire'])}: {rust_type(p['ir'], 'crate::models::')}" for p in required)
        if body and body["required"]:
            args += f", body: {body_type}"
        out.append(f"    pub(crate) fn new(client: &'a C{args}) -> Self {{")
        out.append("        Self {")
        out.append("            client,")
        for p in required:
            out.append(f"            {snake(p['wire'])},")
        for p in optional:
            out.append(f"            {snake(p['wire'])}: None,")
        if body:
            out.append("            body," if body["required"] else "            body: None,")
        out.append("        }")
        out.append("    }")
        for p in optional:
            ident = snake(p["wire"])
            kind, value = setter_type(p["ir"])
            out.append("")
            out.append(doc(f"`{p['wire']}` ({p['in']}): {p['description'] or ''}".rstrip(": "), "    "))
            out.append(f"    pub fn {plain(ident) if not plain(ident) in RUST_RAW else ident}(mut self, value: {kind}) -> Self {{")
            out.append(f"        self.{ident} = Some({value});")
            out.append("        self")
            out.append("    }")
        if body and not body["required"]:
            out.append("")
            out.append(doc(f"The request body (JSON). {body['description'] or ''}".rstrip(), "    "))
            out.append(f"    pub fn body(mut self, value: {body_type}) -> Self {{")
            out.append("        self.body = Some(value);")
            out.append("        self")
            out.append("    }")
        out.append("")
        out.append("    fn spec(&self) -> RequestSpec {")
        for where, var in (("query", "query"), ("header", "headers")):
            req = [p for p in required if p["in"] == where]
            opt = [p for p in optional if p["in"] == where]
            initial = ", ".join(f"({json.dumps(p['wire'])}, {to_query(p['ir'], 'self.' + snake(p['wire']))})" for p in req)
            mut = "mut " if opt else ""
            if req:
                out.append(f"        let {mut}{var}: Vec<(&'static str, String)> = vec![{initial}];")
            else:
                out.append(f"        let {mut}{var}: Vec<(&'static str, String)> = Vec::new();")
            for p in opt:
                out.append(f"        if let Some(value) = &self.{snake(p['wire'])} {{")
                out.append(f"            {var}.push(({json.dumps(p['wire'])}, {to_query(p['ir'], 'value')}));")
                out.append("        }")
        segments = []
        for kind, value in op["segments"]:
            if kind == "literal":
                segments.append(f"Cow::Borrowed({json.dumps(value)})")
            else:
                segments.append(f"Cow::Owned({to_query(value['ir'], 'self.' + snake(value['wire']))})")
        wires = {p["wire"] for p in op["params"] if p["in"] == "query"}
        out.append("        RequestSpec {")
        out.append(f"            operation: {json.dumps(op['id'])},")
        out.append(f"            method: {json.dumps(op['method'])},")
        if body:
            out.append("            body: Some(crate::shared::json_body(&self.body)),")
        else:
            out.append("            body: None,")
        out.append(f"            path: vec![{', '.join(segments)}],")
        out.append("            query,")
        out.append("            headers,")
        out.append(f"            accepts_language: {str('lang' in wires).lower()},")
        out.append(f"            accepts_image_aliases: {str('imageAliases' in wires).lower()},")
        out.append("        }")
        out.append("    }")
        out.append("}")
        out.append("")
        out.append(f"impl {name}<'_, crate::Client> {{")
        out.append("    /// Sends the request and gives the value of the answer.")
        out.append(f"    pub async fn send(self) -> Result<{result}> {{")
        out.append("        self.client.execute(self.spec()).await.map(Response::into_value)")
        out.append("    }")
        out.append("")
        out.append("    /// Sends the request and gives the value with the headers of the answer.")
        out.append(f"    pub async fn send_with_meta(self) -> Result<Response<{result}>> {{")
        out.append("        self.client.execute(self.spec()).await")
        out.append("    }")
        out.append("}")
        out.append("")
        out.append(f"impl<'a> IntoFuture for {name}<'a, crate::Client> {{")
        out.append(f"    type Output = Result<{result}>;")
        out.append(f"    type IntoFuture = BoxFuture<'a, Result<{result}>>;")
        out.append("")
        out.append("    fn into_future(self) -> Self::IntoFuture {")
        out.append("        Box::pin(self.send())")
        out.append("    }")
        out.append("}")
        out.append("")
        out.append('#[cfg(feature = "blocking")]')
        out.append(f"impl {name}<'_, crate::blocking::Client> {{")
        out.append("    /// Sends the request and gives the value of the answer.")
        out.append(f"    pub fn send(self) -> Result<{result}> {{")
        out.append("        self.client.execute(self.spec()).map(Response::into_value)")
        out.append("    }")
        out.append("")
        out.append("    /// Sends the request and gives the value with the headers of the answer.")
        out.append(f"    pub fn send_with_meta(self) -> Result<Response<{result}>> {{")
        out.append("        self.client.execute(self.spec())")
        out.append("    }")
        out.append("}")
        out.append("")
        params = []
        call = []
        for p in required:
            ident = snake(p["wire"])
            kind, value = setter_type(p["ir"])
            params.append(f"{ident}: {kind}")
            call.append(value.replace("value", ident))
        if body and body["required"]:
            params.append(f"body: {body_type}")
            call.append("body")
        client_methods.append((op, method, name, params, call, summary))
    for flavour, cfg in (("crate::Client", None), ("crate::blocking::Client", "blocking")):
        if cfg:
            out.append(f'#[cfg(feature = "{cfg}")]')
        out.append(f"impl {flavour} {{")
        first = True
        for op, method, name, params, call, summary in client_methods:
            if not first:
                out.append("")
            first = False
            out.append(doc(summary, "    "))
            out.append("    ///")
            out.append(f"    /// `{op['method']} {op['path']}`: see [`{name}`] for its parameters.")
            args = "".join(f", {p}" for p in params)
            out.append(f"    pub fn {method}(&self{args}) -> {name}<'_, Self> {{")
            out.append(f"        {name}::new(self{''.join(', ' + c for c in call)})")
            out.append("    }")
        out.append("}")
        out.append("")
    return "\n".join(out).rstrip() + "\n"


HEADER = ("// Generated by scripts/generate.py from schema/" + SCHEMA.name + " (schema {schemaHash}).\n"
          "// Do not edit: change the generator and run scripts/generate.sh.")


def main():
    document = json.loads(SCHEMA.read_text())
    if not str(document.get("openapi", "")).startswith("3.1"):
        fail("the contract is not OpenAPI 3.1")
    source = json.loads(SOURCE.read_text())
    contract = Contract(document)
    (ROOT / "src" / "models.rs").write_text(models(contract, source))
    (ROOT / "src" / "requests.rs").write_text(requests(contract, source))
    print(f"PASS {len(contract.types)} types, {len(contract.operations)} operations, schema {source['schemaHash']}")


if __name__ == "__main__":
    main()
