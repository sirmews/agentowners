from db import session
from models import Order


def run(days=90):
    cutoff = days_ago(days)
    session.query(Order).filter(Order.status == "cancelled", Order.updated_at < cutoff).delete()
    session.commit()
