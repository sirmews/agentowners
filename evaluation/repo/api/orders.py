from flask import Blueprint, jsonify

bp = Blueprint("orders", __name__, url_prefix="/v1/orders")


@bp.get("/<int:order_id>")
def get_order(order_id):
    order = load_order(order_id)
    return jsonify({"id": order.id, "customer": order.customer_id, "status": order.status})
