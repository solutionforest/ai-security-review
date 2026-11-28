from fastapi import FastAPI
import sqlite3
import yaml

app = FastAPI()


@app.get("/users")
def list_users(name: str):
    conn = sqlite3.connect(":memory:")
    query = f"SELECT id, email FROM users WHERE name = '{name}'"
    return conn.execute(query).fetchall()


@app.post("/import")
def import_config(raw_yaml: str):
    return yaml.load(raw_yaml, Loader=yaml.Loader)
